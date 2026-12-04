//! The LOD resident set: the base level once, the fine bands per anchor.
//!
//! Tiles are drawn at a level chosen from great-circle distance to the
//! player. Level 7 covers the globe and is uploaded once; levels 8 to 11 are
//! generated as bands around an anchor on the compute pool whenever the player
//! has moved `REGEN_DISTANCE_M` from the last one, and the fine regions of
//! the storage buffer are rewritten when the set lands. The partition rule
//! the GPU applies, and the record it reads, are in
//! `openspec/changes/hexagon-lod/design.md`, "Implementation decisions".

use super::GpuCell;
use super::column::{self, ColumnTier};
use super::lattice::{Lattice, LocalCell};
use super::terrain::{planet_radius, surface_code, surface_height};
use super::topology::{DualCell, midpoint};
use crate::config::ColumnSettings;
use bevy::{
    prelude::*,
    render::extract_resource::ExtractResource,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use pbd_core::cell_key;
use pbd_core::edits::Edits;
use std::{
    collections::HashMap,
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// The coarsest level, resident for the whole globe: four under the
/// finest, so 163,842 cells on a level-11 world (Tenebris's level 7) and
/// 655,362 on a level-12 one (`intro-cutscene` design 23x).
pub fn base_level() -> u8 {
    finest_level() - 4
}
/// The tier a player stands on: the live planet's
/// (`TerrainConfig::finest_level`). `tile_width_m(finest_level())` is the
/// gold standard on Tenebris's radius; `lattice` pins it.
pub fn finest_level() -> u8 {
    super::terrain::planet_finest_level()
}
/// The fine levels in ascending order; index `k` is level
/// `base_level() + 1 + k`.
pub fn fine_levels() -> [u8; 4] {
    let first = base_level() + 1;
    [first, first + 1, first + 2, first + 3]
}
/// Room for the largest base any carried world has: its base level's
/// cell count, `10 * 4^L + 2` (`intro-cutscene` 23x).
///
/// `PBD_OWN_BASE_ONLY` (a capture instrument for a software renderer)
/// leaves room for the launched world's own base alone: a base level 9
/// world's cells are 226 MB in one buffer, past lavapipe's 128 MB binding
/// limit, and a capture that never leaves its world needs none of it.
pub fn base_capacity() -> u32 {
    if std::env::var_os("PBD_OWN_BASE_ONLY").is_some() {
        return 0;
    }
    let level = super::terrain::largest_finest_level() - 4;
    pbd_core::cell_key::point_count(level) as u32
}
/// The fine levels' band radii on Tenebris, great-circle metres, in
/// `fine_levels()` order. Each halves as the tile halves.
pub const TENEBRIS_BAND_M: [f32; 4] = [2_400.0, 1_200.0, 600.0, 300.0];
/// Outer radius of each fine level's band, great-circle metres from the
/// player, in `fine_levels()` order: Tenebris's, scaled by the live finest
/// cell's width against Tenebris's, so every world's bands hold the same
/// number of cells and fit the same capacity (design 23x). Exactly
/// `TENEBRIS_BAND_M` on Tenebris.
pub fn band_m() -> [f32; 4] {
    let scale = cell_scale();
    TENEBRIS_BAND_M.map(|band| band * scale)
}
/// The live finest cell's width against Tenebris's: `(R / 4,800 m) *
/// 2^(11 - L)`, exactly one on Tenebris; 0.75 on Sequoia and Necromoria
/// (2.12 m cells), one on Metropoline (9,600 m at level 12).
pub fn cell_scale() -> f32 {
    let level = i32::from(finest_level()) - i32::from(super::terrain::TENEBRIS_FINEST_LEVEL);
    super::terrain::planet_radius() / super::terrain::TENEBRIS_RADIUS / 2_f32.powi(level)
}
/// Records per fine level in the storage buffer. The level-11 band is the
/// largest at about 52,000 cells.
pub const FINE_CAPACITY: u32 = 65_536;
/// How far the player walks from the anchor before the fine set is rebuilt.
/// The bands extend past their radii by this much so the live bands, which
/// move with the player, never leave the resident set.
pub const REGEN_DISTANCE_M: f32 = 40.0;
/// Metres of extra margin per metre of height above the ground. Aloft the
/// bands are laid this much wider and rebuilt this much less often: at flight
/// speeds a 40 m margin is a rebuild every few frames, and from a kilometre up
/// a band a few hundred metres behind the ship is detail no one can see is
/// stale (`far-side-flight`).
pub const REGEN_PER_HEIGHT: f32 = 0.3;

/// The rebuild margin at a height above the ground: the walk's
/// `REGEN_DISTANCE_M` on the ground, growing with height.
pub fn regen_m(height: f32) -> f32 {
    REGEN_DISTANCE_M + REGEN_PER_HEIGHT * height.max(0.0)
}

/// Mean centre-to-centre tile width at a level, metres, on the shipped radius.
pub fn tile_width_m(level: u8) -> f32 {
    1.2087 * planet_radius() / (1u32 << level) as f32
}

/// How far each fine band reaches across the ground, great-circle metres from
/// the point under the player, for a player `player_radius` from the planet's
/// centre over ground at `ground_radius`. A band is a SLANT radius: the ground
/// within `band_m()[k]` of the player's eye, not of the ground under it. From
/// height `h` it reaches the ground out to about `sqrt(B^2 - h^2)`, exactly
/// by the triangle through the centre, and not at all once `h >= B`. So from a
/// kilometre up there is no finest band to build or draw: its nearest tile
/// would be a kilometre away (`far-side-flight`). Standing on the ground this
/// is `band_m()` itself.
pub fn live_bands_m(player_radius: f32, ground_radius: f32) -> [f32; 4] {
    let height = (player_radius - ground_radius).max(0.0) as f64;
    // The triangle through the centre, drawn on the sphere every band is
    // measured on (great-circle metres at planet_radius(), as `metres_from_anchor`
    // measures), so on the ground it is `band_m()` exactly. In f64: the cosine is
    // within 1e-5 of one, where f32's acos loses a metre in three hundred.
    let ground = planet_radius() as f64;
    let eye = ground + height;
    std::array::from_fn(|k| {
        let band = band_m()[k] as f64;
        if height >= band {
            return 0.0;
        }
        let cos =
            ((eye * eye + ground * ground - band * band) / (2.0 * eye * ground)).clamp(-1.0, 1.0);
        ((cos.acos() * ground) as f32).min(band_m()[k])
    })
}

/// The cosine of a fine level's nominal band radius. `LodParams::of` is what
/// the GPU actually compares against, since a truncated band is complete to
/// less than its nominal radius; this is the nominal value the tests pin.
#[cfg(test)]
pub fn band_cos(level: u8) -> f32 {
    let k = (level - fine_levels()[0]) as usize;
    (band_m()[k] / planet_radius()).cos()
}

/// A cell's inputs to its GPU record, whichever generator produced it.
struct CellSource<'a> {
    direction: Vec3,
    corners: &'a [Vec3],
    neighbor_directions: &'a [Vec3],
    level: u8,
    owners: [Vec3; 2],
    /// The seed the shaders roll from: the old hash of its address.
    id: u32,
    /// The tree it stands: the finest cell's id at its centre.
    tree: u32,
    /// The exact key its edits are saved by, or `NO_KEY` on the base.
    key: u32,
}

/// One height per direction, memoised: neighbours and edge midpoints are
/// shared between records and the noise is the expensive part.
#[derive(Default)]
struct Heights(HashMap<[u32; 3], f32>);

impl Heights {
    fn at(&mut self, direction: Vec3) -> f32 {
        *self
            .0
            .entry(direction.to_array().map(f32::to_bits))
            .or_insert_with(|| surface_height(direction))
    }
}

/// The record the shaders read. Neighbour heights are real, below sea level
/// included; the fine floor per side is the height at that edge's midpoint,
/// which is the level below's midpoint cell; owners are the level below's
/// cells this one belongs to.
/// How far down a wall must reach to meet the ground a FINER band draws along
/// this edge: the lowest cap on it, not the height at its middle.
///
/// The wall from this cell's cap to its neighbour's is what closes the step
/// between them, and where the neighbour's region is drawn one level finer it
/// has to reach the finer caps instead. That used to be a single sample, the
/// height at the shared edge's midpoint, and a finer band draws SEVERAL cells
/// along that edge: any of them lower than the one sample is ground the wall's
/// foot hangs above, and what shows through the gap is sky. Measured over four
/// thousand land edges at the spawn, the midpoint stood 0.45 m above the
/// lowest cap on average and 2.0 m at worst, with one edge in eighty short by
/// more than a whole cell - which is the slivers of sky between the terrace
/// rows of a far hillside.
///
/// Nine samples across the edge, which is finer than any band that can draw
/// against it, and the midpoint is one of them, so this can only ever reach
/// further down than it did.
fn fine_floor(here: Vec3, neighbor: Vec3, heights: &mut Heights) -> f32 {
    let mut floor = heights.at(midpoint(here, neighbor));
    for step in 1..FLOOR_SAMPLES {
        let f = step as f32 / FLOOR_SAMPLES as f32;
        floor = floor.min(heights.at((here * (1.0 - f) + neighbor * f).normalize()));
    }
    floor
}

/// Samples across a shared edge when measuring its fine floor. A band is one
/// level finer than the band it meets, so at most a couple of cells stand on
/// an edge; seventeen is well past that, and measured against a 64-sample
/// ground truth it leaves the floor 0.05 m high on average against the nine
/// samples' 0.11 m. The cost is paid once per record, at build time.
const FLOOR_SAMPLES: usize = 17;

/// Which sides of a record carry a fine floor.
///
/// The shader reads a floor in ONE place, the wall branch of
/// `planet_surface.wgsl`, and only on a level coarser than the finest, where
/// the neighbour across that side is inside the next finer band. Seventeen
/// samples on every side of every cell was ninety-seven percent of a sixteen
/// second rebuild, measured on the owner's desktop, and almost none of it was
/// ever read (`openspec/changes/fine-set-in-a-second/design.md`). A side the
/// rule skips carries the neighbour's own height, which is what its wall
/// reaches down to anyway, so even a read the rule missed draws the wall a
/// finest-level side draws.
#[derive(Clone, Copy)]
enum FloorRule {
    /// Every side: the base, which is built once and serves every anchor.
    Every,
    /// Sides whose neighbour's direction dotted with `anchor` exceeds `cos`,
    /// or, for the partition this set replaces, dotted with `also.0` exceeds
    /// `also.1`: the landing's cross-fade draws that one's walls too
    /// (`detail-fade`).
    Within {
        anchor: Vec3,
        cos: f32,
        also: Option<(Vec3, f32)>,
    },
    /// No side: the finest level, which nothing is drawn finer than.
    None,
}

impl FloorRule {
    fn reads(self, neighbor: Vec3) -> bool {
        match self {
            FloorRule::Every => true,
            FloorRule::Within { anchor, cos, also } => {
                neighbor.dot(anchor) > cos || also.is_some_and(|(a, c)| neighbor.dot(a) > c)
            }
            FloorRule::None => false,
        }
    }
}

fn record(source: CellSource, heights: &mut Heights, rule: FloorRule) -> GpuCell {
    let height = heights.at(source.direction);
    let degree = source.corners.len();
    let mut corners = [[0.; 4]; 6];
    let mut floors = [0.; 6];
    let mut occlusion = 0.;
    for side in 0..degree {
        let corner = source.corners[side];
        let neighbor = source.neighbor_directions[side];
        let neighbor_height = heights.at(neighbor);
        corners[side] = [corner.x, corner.y, corner.z, neighbor_height];
        floors[side] = if rule.reads(neighbor) {
            fine_floor(source.direction, neighbor, heights)
        } else {
            neighbor_height
        };
        let separation = (source.direction.distance(neighbor) * planet_radius()).max(1.);
        occlusion += ((neighbor_height - height) / separation).clamp(0., 1.);
    }
    let skylight = 1. - occlusion / degree as f32 * 0.55;
    let [a, b] = source.owners;
    GpuCell {
        direction_height: [
            source.direction.x,
            source.direction.y,
            source.direction.z,
            height,
        ],
        corners,
        metadata: [
            degree as u32 | (source.level as u32) << 8,
            surface_code(source.direction, height),
            (skylight * 65535.) as u32,
            source.id,
        ],
        owner_a: [a.x, a.y, a.z, floors[0]],
        owner_b: [b.x, b.y, b.z, floors[1]],
        floors: [floors[2], floors[3], floors[4], floors[5]],
        spare: [
            source.tree,
            source.key,
            0,
            river_word(source.direction, source.level),
        ],
    }
}

/// A far cell's river (`ocean-environments` design 13): its water surface,
/// metres, as `f32` bits in `spare[3]`, nought where no river runs. The water
/// pass draws it as it draws the sea, as a sheet over the cell, and fades it
/// against the near tier's own water.
pub const RIVER_WORD_NONE: u32 = 0;

fn river_word(direction: Vec3, level: u8) -> u32 {
    let cell_m = 2.833 * (1u32 << (super::finest_level().saturating_sub(level) as u32)) as f32;
    let cfg = super::terrain::terrain_config();
    pbd_core::rivers::far_surface(cfg, direction, cell_m)
        .or_else(|| pbd_core::rivers::flood_top(cfg, direction))
        .map_or(RIVER_WORD_NONE, |m| m.max(0.001).to_bits())
}

/// Fill the river cache round `points` (`river-cache` design 11): every
/// fine level's cells within `corridor_m` (and a cell) of each point, asked
/// what a fine set asks of them (their heights and their neighbours', the
/// far sheet's word, and at the finest level a column's water), so a later
/// rebuild finds the river terms worked out. The cells are the lattice's own,
/// whose directions are the same floats whatever the anchor. Returns the
/// cells asked about.
pub fn fill_river_cache(points: &[Vec3], corridor_m: f32) -> usize {
    let cfg = super::terrain::terrain_config();
    let Some(settings) = cfg.rivers.as_ref() else {
        return 0;
    };
    let map = pbd_core::rivers::map(cfg, settings);
    let mut lattice = Lattice::default();
    let mut seen: std::collections::HashSet<[u32; 3]> = Default::default();
    for &p in points {
        for &level in &fine_levels() {
            let cell_m = crate::river_fill::cell_m(level);
            let reach = (corridor_m + cell_m) / planet_radius();
            for local in lattice.cells_in_band(level, p, 0.0, reach) {
                let d = local.cell.direction;
                if !seen.insert([level as u32, d.x.to_bits(), d.y.to_bits() ^ d.z.to_bits()])
                    || !map.may_reach(d)
                {
                    continue;
                }
                std::hint::black_box(surface_height(d));
                for &n in &local.neighbor_directions {
                    std::hint::black_box(surface_height(n));
                }
                std::hint::black_box(river_word(d, level));
                if level == super::finest_level() {
                    std::hint::black_box(pbd_core::rivers::water(cfg, d));
                }
            }
        }
    }
    seen.len()
}

/// Fill the swamp pools' memo round `center` (`swamps`, "Swamp water is not
/// cached the way rivers are"): every fine level's cells within `radius_m`
/// asked for their top as the ground and the records ask it, at the surface
/// and at its floor, so a later rebuild finds a swamp's pool tests worked
/// out. Only swamp cells run the pool test; elsewhere the top is cheap.
/// Returns the cells asked about.
pub fn fill_swamp_cache(center: Vec3, radius_m: f32) -> usize {
    let cfg = super::terrain::terrain_config();
    if cfg.swamps.is_none() {
        return 0;
    }
    let mut lattice = Lattice::default();
    let mut asked = 0;
    for &level in &fine_levels() {
        let reach = radius_m / planet_radius();
        for local in lattice.cells_in_band(level, center, 0.0, reach) {
            let d = local.cell.direction;
            let h = surface_height(d);
            if pbd_core::planet_gen::biome_at(cfg, d, h) != pbd_core::planet_gen::Biome::Swamp {
                continue;
            }
            std::hint::black_box(pbd_core::planet_gen::top_material(cfg, d, h));
            std::hint::black_box(pbd_core::planet_gen::top_material(cfg, d, h.floor()));
            asked += 1;
        }
    }
    asked
}

/// The base level's records from the whole-sphere dual. Owners are the cell
/// itself: the base has no level below it to be partitioned by.
///
/// Every side carries its floor, because the finer band the base meets moves
/// with every anchor; so this is the most expensive thing the planet builds,
/// and it is built on every core, in chunks joined in order.
pub fn base_records(cells: &[DualCell]) -> Vec<GpuCell> {
    let build = |range: Range<usize>| -> Vec<GpuCell> {
        let mut heights = Heights::default();
        let mut neighbors = Vec::with_capacity(6);
        range
            .map(|index| {
                let cell = &cells[index];
                neighbors.clear();
                neighbors.extend(cell.neighbors.iter().map(|&n| cells[n].direction));
                record(
                    CellSource {
                        direction: cell.direction,
                        corners: &cell.corners,
                        neighbor_directions: &neighbors,
                        level: base_level(),
                        owners: [cell.direction; 2],
                        id: index as u32,
                        tree: 0,
                        key: crate::planet::NO_KEY,
                    },
                    &mut heights,
                    FloorRule::Every,
                )
            })
            .collect()
    };
    let threads = build_threads();
    let chunk = cells.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..cells.len())
            .step_by(chunk)
            .map(|start| {
                scope.spawn(super::terrain::carry(move || {
                    build(start..(start + chunk).min(cells.len()))
                }))
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a chunk of the base"))
            .collect()
    })
}

/// What [`FineSet::apply`] did with an edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    /// Its column was written (and adopted, if it was past the edge).
    Written,
    /// The column already held it, or refused the layer (bedrock).
    Unchanged,
    /// The tier has no record for the cell: the next build reads the edits.
    Beyond,
    /// The cell needed adopting and the tier is full.
    Full,
}

/// The fine levels around one anchor, with the finest level's neighbour
/// table for the walker's contact.
#[derive(Clone)]
pub struct FineSet {
    pub anchor: Vec3,
    /// Records per level in `fine_levels()` order, each at most `FINE_CAPACITY`.
    /// Shared, written through `Arc::make_mut` (run 10: an edit or a water
    /// tick cloned all four levels, ~9 ms of the main thread, to change the
    /// finest one).
    pub(crate) levels: [Arc<Vec<GpuCell>>; 4],
    /// Neighbour indices into `levels[3]`, `u32::MAX` off the set.
    pub finest_neighbors: Vec<[u32; 6]>,
    /// The angular radius the finest level is complete to: the band plus the
    /// walk, or less when capacity truncated the band.
    finest_radius: f32,
    /// Per level, the radius in metres out to which this level is resident AND
    /// complete, clamped to its nominal band. This is the radius the partition
    /// hides the coarser level inside, so what is hidden always has a
    /// replacement: a truncated band stops hiding where it stops existing.
    complete: [f32; 4],
    /// The live band radii this set was laid for (`live_bands_m` at the height
    /// it was requested from); zero for a band it did not lay.
    live: [f32; 4],
    /// The rebuild margin this set was laid with (`regen_m`).
    regen: f32,
    /// Per level, the ring its records span round the anchor, metres: inner
    /// and outer (`lay_band`). What a landing's cross-fade checks the old
    /// partition against (`fade_covered`).
    rings: [[f32; 2]; 4],
    /// The share of each band its cross-fade ring spans inward from the band's
    /// edge (`distance-lod-fade`): the records hold both levels across it.
    width: f32,
    /// How far, metres, the fade centre may stand from the anchor with every
    /// level's ring still inside the records (`distance-lod-fade`).
    fit_m: f32,
    /// The voxel columns for the innermost part of the finest level: what makes
    /// a cave, an overhang and a block to remove expressible at all. Built on
    /// this same task, because the records carry their own slots.
    pub columns: ColumnTier,
    /// The river's final water out to the finest band (`river-cache` design
    /// 14): read from its cache or built, on this same task, so the water
    /// lands with its ground.
    pub river: std::sync::Arc<crate::river_band::RiverBand>,
    /// The finest records by cell key, built on first use: a key's record
    /// without a search of every record (2026-11-23: `material_of` and the
    /// tree test searched the ~3900 records per call, thousands of calls a
    /// frame in a bot's plan).
    finest_index: std::sync::OnceLock<HashMap<u32, usize>>,
    /// The finest records by a 16 m grid over the sphere, built on first use:
    /// the records near the eye without a pass over every record (run 9: the
    /// interact offers scanned them all on every frame the eye moved).
    finest_grid: std::sync::OnceLock<std::sync::Arc<HashMap<[i32; 3], Vec<u32>>>>,
}

/// A level's records to write: its own copy, made only if another set
/// still shares them.
fn cow(level: &mut Arc<Vec<GpuCell>>) -> &mut Vec<GpuCell> {
    Arc::make_mut(level)
}

/// The side of a cell of [`FineSet::finest_near`]'s grid, metres.
const NEAR_GRID_M: f32 = 16.0;

impl FineSet {
    /// The finest record holding cell `key`, by the index.
    /// The indices into [`Self::finest_records`], ascending, of every record
    /// whose direction lies within `metres` along the ground of `toward` (and
    /// a few more beyond): a superset of what a pass over every record with
    /// `up.dot(toward) >= cos(metres / R)` keeps, in the same order, so a scan
    /// over these finds what the full pass found.
    pub fn finest_near(&self, toward: Vec3, metres: f32) -> Vec<usize> {
        // MEASUREMENT (run 9's before and after in one sitting, one exe):
        // `PBD_NEAR_FULL_SCAN=1` hands back every record, as the scans were.
        static FULL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *FULL.get_or_init(|| std::env::var_os("PBD_NEAR_FULL_SCAN").is_some()) {
            return (0..self.levels[3].len()).collect();
        }
        let Some(dir) = toward.try_normalize() else {
            return Vec::new();
        };
        let grid = self
            .finest_grid
            .get_or_init(|| std::sync::Arc::new(near_grid(&self.levels[3])));
        let at = dir * planet_radius();
        let (lo, hi) = (
            near_bucket(at - Vec3::splat(metres)),
            near_bucket(at + Vec3::splat(metres)),
        );
        let mut out = Vec::new();
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    if let Some(v) = grid.get(&[x, y, z]) {
                        out.extend(v.iter().map(|&i| i as usize));
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    pub fn finest_index_of(&self, key: u32) -> Option<usize> {
        self.finest_index
            .get_or_init(|| levels_index(&self.levels[3]))
            .get(&key)
            .copied()
    }

    /// Per fine level, the ring its records span round the anchor, metres.
    pub fn rings(&self) -> [[f32; 2]; 4] {
        self.rings
    }

    /// This set as the partition its successor replaces (`detail-fade`).
    pub fn replaced(&self) -> Replaced {
        Replaced {
            anchor: self.anchor,
            complete: self.complete,
            width: self.width,
            fit_m: self.fit_m,
        }
    }

    /// How far the fade centre may stand from the anchor, metres
    /// (`distance-lod-fade`).
    pub fn fit_m(&self) -> f32 {
        self.fit_m
    }

    /// The angular radius the finest level is complete to, which is where the
    /// walker's contact stops trusting it.
    pub fn finest_radius(&self) -> f32 {
        self.finest_radius
    }

    /// The finest level's records, which are the ones a column belongs to.
    pub fn finest_records(&self) -> &[GpuCell] {
        &self.levels[3]
    }

    /// The level this set draws a direction at: the finest band whose
    /// COMPLETE radius reaches it, or `None` where only the base draws. The
    /// same `complete` array the partition uploads, so what this answers is
    /// what the GPU is drawing, not what the nominal bands promise.
    pub fn level_at(&self, direction: Vec3) -> Option<u8> {
        let metres = direction
            .normalize_or(Vec3::Y)
            .dot(self.anchor)
            .clamp(-1.0, 1.0)
            .acos()
            * planet_radius();
        fine_levels()
            .iter()
            .zip(&self.complete)
            .rev()
            .find(|(_, radius)| **radius > 0.0 && metres <= **radius)
            .map(|(level, _)| *level)
    }

    /// Whether this set no longer serves a player `moved` metres from its
    /// anchor whose live bands are `live`: a band now live that the set did
    /// not lay, or a live band about to outrun what was laid. On the ground
    /// that is the walk rule, `moved > REGEN_DISTANCE_M`; higher up the set
    /// was laid with a wider margin (`regen_m`), so fast flight rebuilds far
    /// less often. A set with fine bands, seen from high
    /// enough that none is live, is replaced once by an empty one, with a
    /// margin so hovering at the edge does not flip it back and forth.
    pub fn outrun(&self, live: &[f32; 4], moved: f32, clear_of_all: bool) -> bool {
        let outran = live
            .iter()
            .zip(&self.live)
            .filter(|(now, _)| **now > 0.0)
            .any(|(now, laid)| *laid <= 0.0 || moved > laid - now + self.regen);
        outran || clear_of_all && self.live.iter().any(|m| *m > 0.0)
    }

    /// The live radii this set was laid for.
    pub fn live(&self) -> [f32; 4] {
        self.live
    }

    /// Great-circle metres from this set's anchor to a direction.
    pub fn metres_from_anchor(&self, direction: Vec3) -> f32 {
        direction
            .normalize_or(Vec3::Y)
            .dot(self.anchor)
            .clamp(-1.0, 1.0)
            .acos()
            * planet_radius()
    }

    /// Make one cell's record agree with the column under it, after an edit.
    ///
    /// The GPU rebuilds the geometry from what it is sent, so what is sent has
    /// to be the whole truth: the runs say what is underground and the RECORD
    /// says where the surface is. Repacking one and leaving the other is a
    /// world where the hole is real and the lid over it is too.
    pub fn reconcile(&mut self, record: usize) {
        let Some(&slot) = self.columns.slots.get(record) else {
            return;
        };
        let Some(column) = self.columns.columns.get(slot).cloned() else {
            return;
        };
        column::reconcile_surface(
            cow(&mut self.levels[3]),
            &self.finest_neighbors,
            record,
            &column,
        );
    }

    /// Where the sea's sheet lies over the tier, from its columns, the sea's
    /// reach and the light (`planet::column::mark_sea`): after any change to
    /// a column, and again once the light is re-baked.
    pub fn mark_sea(&mut self) {
        column::mark_sea(&self.columns, cow(&mut self.levels[3]));
        // And where the rule's water is the sea's (`dry-holes` design 4).
        self.columns.water.joined = self.columns.sea_joined();
    }

    /// The column a finest record would have if the tier adopted it now:
    /// solid, as the rim is, with the save's edits for its cell. What an edit
    /// reads the material it takes from, before anything is committed.
    pub fn adoptable(&self, record: usize, edits: &Edits) -> Option<pbd_core::column::Column> {
        let cell = self.levels[3].get(record)?;
        Some(pbd_core::column::generate_edited_solid(
            super::terrain::terrain_config(),
            Vec3::from_slice(&cell.direction_height[..3]),
            edits.for_cell(cell.key()),
        ))
    }

    /// Adopt a column for a finest record outside the tier; see
    /// `ColumnTier::adopt`.
    pub fn adopt(&mut self, record: usize, column: pbd_core::column::Column) -> bool {
        self.columns.adopt(
            cow(&mut self.levels[3]),
            &self.finest_neighbors,
            record,
            column,
        )
    }

    /// Write one layer of a record's column and bring round everything the
    /// tier derives from that column: the record's runs and its neighbours'
    /// (their flanks clip against it), the sea's flood and the water queue
    /// (`water-flow` decision 5) and the surface the heightfield draws. Not
    /// the light or the sea's sheet, which the caller re-bakes and marks
    /// (`mark_sea`) once for however many layers it wrote. `edits` are the save's as they stand, the edit
    /// included. `false`, changing nothing, where the record has no column or
    /// the column refused the layer (bedrock does).
    ///
    /// One path for an edit (`apply_edit`) and for a landing's replay
    /// ([`FineSet::replay`]), so the two cannot bring a column round
    /// differently.
    pub fn write_layer(
        &mut self,
        record: usize,
        layer: usize,
        material: pbd_core::terrain::Material,
        edits: &Edits,
    ) -> bool {
        if !self.columns.set_layer(record, layer, material) {
            return false;
        }
        self.columns.repack(record);
        for &neighbor in self.finest_neighbors[record].iter() {
            if neighbor != u32::MAX {
                self.columns.repack(neighbor as usize);
            }
        }
        // The sea floods what this opened onto it, and the cell and its
        // neighbours are queued for the rule, so a dig beside water or a
        // poured source starts it moving.
        let flooded = self.columns.water_after_edit(record, layer, edits);
        for &slot in &flooded {
            self.columns.repack_slot(slot);
        }
        // And the SURFACE, which is a second representation of where the
        // ground is: the terrain pass draws its cap from the cell record and
        // every neighbour draws its wall down to it.
        self.reconcile(record);
        // A change to a river's flow: the river band's water within the
        // rule's reach (and a fall's run below it) is built again by the next
        // job with this edit in it, and cached again (`river-cache` design 14;
        // the owner: "water rebuild is only when a player influences the flow
        // of the river").
        let at = Vec3::from_slice(&self.levels[3][record].direction_height[..3]);
        if pbd_core::rivers::near(
            super::terrain::terrain_config(),
            at,
            crate::river_band::EDIT_REACH_M,
        ) {
            crate::river_band::drop_round(
                at,
                crate::river_band::EDIT_REACH_M,
                self.levels[3]
                    .iter()
                    .map(|c| (c.key(), Vec3::from_slice(&c.direction_height[..3]))),
            );
        }
        // Where the sea's sheet lies is not marked here: the sea's reach can
        // change anywhere the dig joins to it, and its shade is the light's,
        // so the caller marks the whole tier once, after the light is
        // re-baked (`mark_sea`): a pit dug below sea level is dry until the
        // sea comes in.
        true
    }

    /// APPLY (`edit-pipeline` 5): bring the tier round to one accepted edit,
    /// whoever accepted it (this player's click, a world process, a server).
    /// It cannot refuse: the edit is already the world's. `edits` hold it.
    ///
    /// A cell the tier has a column for has its layer written; a cell past
    /// the tier's edge is adopted, as a click past the edge is; a cell the
    /// tier does not reach at all is left to the next build, which reads
    /// `edits`. Not the light or the sea's sheet, which the caller re-bakes
    /// once for however many edits it applied ([`FineSet::finish_edits`]).
    pub fn apply(&mut self, edit: pbd_core::edits::Edit, edits: &Edits) -> Applied {
        let Some(record) = self.levels[3].iter().position(|c| c.key() == edit.cell) else {
            return Applied::Beyond;
        };
        // Already so: an edit this tier took when it was made here, coming
        // back from the server (design 20), costs nothing.
        if self
            .columns
            .column(record)
            .is_some_and(|c| c.material(usize::from(edit.layer)) == edit.material)
        {
            return Applied::Unchanged;
        }
        let mut adopted = false;
        if self.columns.column(record).is_none() {
            let Some(column) = self.adoptable(record, edits) else {
                return Applied::Beyond;
            };
            if !self.adopt(record, column) {
                return Applied::Full;
            }
            adopted = true;
        }
        if self.write_layer(record, usize::from(edit.layer), edit.material, edits) || adopted {
            Applied::Written
        } else {
            Applied::Unchanged
        }
    }

    /// A dock pump's cell drained (`vehicle-yards` design 11): written as
    /// [`FineSet::apply`] writes an edit, but the water rule is not queued
    /// for it, so the water beside a part-drained layer does not renew the
    /// cell the pump took. A cell the tier does not hold is left to the next
    /// build, which reads the edits.
    pub fn apply_pumped(&mut self, edit: pbd_core::edits::Edit) -> Applied {
        let Some(record) = self.levels[3].iter().position(|c| c.key() == edit.cell) else {
            return Applied::Beyond;
        };
        if self.columns.column(record).is_none() {
            return Applied::Beyond;
        }
        if !self
            .columns
            .set_layer(record, usize::from(edit.layer), edit.material)
        {
            return Applied::Unchanged;
        }
        self.columns.repack(record);
        for &neighbor in self.finest_neighbors[record].iter() {
            if neighbor != u32::MAX {
                self.columns.repack(neighbor as usize);
            }
        }
        self.reconcile(record);
        Applied::Written
    }

    /// A dock gate's edges changed (`vehicle-yards` design 11): the tier
    /// takes the closed edges, the sea's reach is walked again, and the
    /// cells `queue` names (the gate's and the mouth's, when it lets water
    /// through) are queued for the rule, which brings the sea in.
    pub fn gate_changed(
        &mut self,
        closed: std::sync::Arc<std::collections::BTreeSet<(u32, u32)>>,
        queue: &[(u32, u16)],
    ) {
        self.columns.water.closed = closed;
        self.mark_sea();
        self.columns.queue_cells(queue);
    }

    /// The shipyards' coping lamps changed: the tier takes them and its
    /// light is baked again off the main thread.
    pub fn yard_lamps_changed(&mut self, lamps: std::sync::Arc<Vec<(u32, u16)>>) {
        self.columns.water.yard_lamps = lamps;
        self.finish_edits_later();
    }

    /// After one or more [`FineSet::apply`]: the light re-baked and the sea's
    /// sheet marked, once.
    pub fn finish_edits(&mut self) {
        self.columns.relight();
        self.mark_sea();
    }

    /// After one or more [`FineSet::apply`] on the main thread: the light is
    /// left as it was and marked stale, and [`relight_edits`] bakes it and
    /// marks the sea off the main thread (`river-hitches` design 7: the
    /// whole tier's relight is 52 to 64 ms at the spawn).
    pub fn finish_edits_later(&mut self) {
        self.columns.mark_light_stale();
    }

    /// Bring the glowing mushrooms' bits round to the picks as they stand
    /// (`glowing-mushrooms` design 4), each cell built `from_camera_m(dir)`
    /// metres from the camera: a pick taken since the set was built goes
    /// out, never one in sight comes back. Only the cells the picks name are
    /// looked at. Relights once if any burning plant went out or came back.
    /// Returns how many records changed.
    pub fn apply_glow_picks(
        &mut self,
        picks: &pbd_core::edits::GlowPicks,
        chance: f32,
        from_camera_m: impl Fn(Vec3) -> f32,
    ) -> usize {
        let wanted: std::collections::HashSet<u32> = picks.cells().into_iter().collect();
        if wanted.is_empty() {
            return 0;
        }
        let (mut changed, mut relight) = (0, false);
        for record in 0..self.levels[3].len() {
            let cell = &self.levels[3][record];
            let key = cell.key();
            if !wanted.contains(&key) {
                continue;
            }
            let direction = Vec3::from_slice(&cell.direction_height[..3]).normalize_or(Vec3::Y);
            let was = cell.spare[2];
            // A due pick reads as grown only out of sight (`stands_picked`),
            // so nothing comes back in front of the player.
            let now = column::glow_bits(was, key, chance, picks, from_camera_m(direction));
            if now == was {
                continue;
            }
            cow(&mut self.levels[3])[record].spare[2] = now;
            relight |= self
                .columns
                .set_glow(record, now & column::GLOW_FLOWER_BIT != 0);
            changed += 1;
        }
        if relight {
            self.columns.relight();
            self.mark_sea();
        }
        changed
    }

    /// Bring the finest records of the cells `keys` round to the installed
    /// marks and bare cells (`townsfolk` design 39a and 43): a cell marked or
    /// paved since the set was built has its band and loses its tufts on
    /// the frame it is written, not on the world's next open. Only the
    /// records the keys name are looked at. Returns how many changed.
    pub fn apply_road_marks(&mut self, keys: &std::collections::HashSet<u32>) -> usize {
        if keys.is_empty() {
            return 0;
        }
        let road = 1u32 << super::terrain::ROAD_BIT;
        let mut changed = 0;
        for record in 0..self.levels[3].len() {
            let cell = &self.levels[3][record];
            let key = cell.key();
            if !keys.contains(&key) {
                continue;
            }
            let d = Vec3::from_slice(&cell.direction_height[..3]).normalize_or(Vec3::Y);
            let spare = column::mark_bits(cell, key);
            let bare = pbd_core::roads::cleared(d) || pbd_core::roads::paving::bare(d);
            let word = (cell.metadata[1] & !road) | if bare { road } else { 0 };
            if spare == cell.spare[2] && word == cell.metadata[1] {
                continue;
            }
            let cell = &mut cow(&mut self.levels[3])[record];
            cell.spare[2] = spare;
            cell.metadata[1] = word;
            changed += 1;
        }
        changed
    }

    /// Bring a set built from the edits `built` round to the edits as they
    /// stand `now` (`edit-pipeline` 1b): a set is built off the frame from the
    /// edits as they were when it was REQUESTED, and anything accepted while it
    /// was building (a lamp placed, a hole dug) is in the save and in the set
    /// standing, and not in this one. Landed as it is, the lamp goes out and
    /// the hole fills until the next rebuild (the owner, 2026-11-16: "I placed
    /// a lamp but it somehow despawned").
    ///
    /// Each cell edited since has the save's current changes written over its
    /// column. The column was built as generation, then `built`'s changes for
    /// the cell; every layer those named, `now` names again, so the result is
    /// the column a build from `now` makes, worms and rim included. A cell the
    /// tier has no column for is adopted, as an edit past the edge is. Then
    /// one relight. Returns how many cells were replayed.
    pub fn replay(&mut self, built: &Edits, now: &Edits) -> usize {
        let changed = now.changed_since(built);
        if changed.is_empty() {
            return 0;
        }
        let wanted: std::collections::HashSet<u32> = changed.into_iter().collect();
        // In key order, whatever order the records are in: a replay of the
        // same edits onto the same set is the same tier.
        let mut cells: Vec<(u32, usize)> = self.levels[3]
            .iter()
            .enumerate()
            .filter(|(_, cell)| wanted.contains(&cell.key()))
            .map(|(record, cell)| (cell.key(), record))
            .collect();
        cells.sort_unstable();
        let mut replayed = 0;
        for (key, record) in cells {
            if self.columns.column(record).is_none() {
                let Some(column) = self.adoptable(record, now) else {
                    continue;
                };
                if !self.adopt(record, column) {
                    bevy::log::error!(
                        "replay BLOCKED: cell {key} needs a column and the tier is full"
                    );
                    continue;
                }
            }
            for &(layer, material) in now.for_cell(key) {
                self.write_layer(record, usize::from(layer), material, now);
            }
            replayed += 1;
        }
        if replayed > 0 {
            self.columns.relight();
            self.mark_sea();
        }
        replayed
    }

    /// Every saved change this set's columns do not hold, as `(cell, layer,
    /// saved, held)`, in key order: what a rebuild, a replay or a load lost
    /// (the owner, 2026-11-16: "my objects shouldnt be destroyed without any
    /// reason"). Only the cells the tier has a column for; a cell past its
    /// edge is drawn from the heightfield and adopted on its next edit.
    ///
    /// Two differences are the world's and not losses: a dug cell the sea
    /// has flooded since (`volumetric-water` phase 2, derived and never
    /// saved), and saved water whose level the rule has settled differently
    /// at the build (the rule's, `water-flow`).
    pub fn missing_edits(
        &self,
        edits: &Edits,
    ) -> Vec<(
        u32,
        u16,
        pbd_core::terrain::Material,
        pbd_core::terrain::Material,
    )> {
        use pbd_core::terrain::Material;
        let mut missing = Vec::new();
        if edits.is_empty() {
            return missing;
        }
        for (record, cell) in self.levels[3].iter().enumerate() {
            let changes = edits.for_cell(cell.key());
            if changes.is_empty() {
                continue;
            }
            let Some(column) = self.columns.column(record) else {
                continue;
            };
            for &(layer, saved) in changes {
                let held = column.material(usize::from(layer));
                let worlds = (saved == Material::Air && held.is_water())
                    || (saved.is_water() && (held.is_water() || held == Material::Air));
                if held != saved && !worlds && layer != 0 {
                    missing.push((cell.key(), layer, saved, held));
                }
            }
        }
        missing.sort_unstable_by_key(|&(cell, layer, _, _)| (cell, layer));
        missing
    }

    /// Take the column tier out, leaving an empty one. For tests that want the
    /// tier and the records it was stamped into side by side.
    #[cfg(test)]
    pub(crate) fn take_columns(&mut self) -> ColumnTier {
        std::mem::replace(&mut self.columns, ColumnTier::empty())
    }
}

impl LodParams {
    /// The partition this set can actually serve. The anchor is the set's own,
    /// never the live camera: the records exist around the anchor, so hiding a
    /// coarse tile anywhere else is hiding it where nothing replaces it. A set
    /// that is one regeneration behind the player therefore draws a slightly
    /// stale level of detail, which nobody can see, rather than a hole, which
    /// everybody can.
    pub fn of(set: &FineSet) -> Self {
        // A band the set did not lay is 2.0, which no dot product exceeds:
        // cos(0) would still admit a tile exactly at the anchor.
        let cos = |m: f32| {
            if m > 0.0 {
                (m / planet_radius()).cos()
            } else {
                2.0
            }
        };
        Self {
            player: set.anchor,
            bands: Vec4::from_array(set.complete.map(cos)),
            bands_in: Vec4::from_array(set.complete.map(|m| {
                if m > 0.0 {
                    cos(m * (1.0 - set.width))
                } else {
                    2.0
                }
            })),
            fit_m: set.fit_m,
        }
    }

    /// The partition before any fine set is resident: nothing is hidden and no
    /// fine tile draws, so the base covers the globe on its own.
    pub fn base_only() -> Self {
        Self {
            player: Vec3::Y,
            bands: Vec4::splat(2.0),
            bands_in: Vec4::splat(2.0),
            fit_m: 0.0,
        }
    }
}

/// A stable identity for a fine cell across regenerations, so its tree and
/// its texture variation do not reshuffle when the set is rebuilt. It is the
/// shaders' seed and nothing else: it collides, so edits go by `exact_key`.
fn stable_id(cell: &LocalCell) -> u32 {
    cell_key::old_hash(cell.point.into())
}

/// The key a fine cell's edits are saved and found by (`exact-cell-keys`):
/// its address packed, the same from whichever face's triangle met it.
fn exact_key(cell: &LocalCell) -> u32 {
    cell_key::key(cell.point.into()).expect("the fine levels carry keys")
}

/// The tree a cell stands (`distance-lod-fade`): the stable id of the finest
/// cell at its centre. A coarse cell's centre is a cell centre at every finer
/// level, at its lattice coordinates doubled per level, so the coarse cell's
/// tree is the fine tree that stands there: the same point, the same roll.
fn tree_id(cell: &LocalCell) -> u32 {
    let finest = *fine_levels().last().expect("fine levels");
    let p = cell.point;
    let shift = u32::from(finest.saturating_sub(p.level));
    cell_key::old_hash(cell_key::Address {
        face: p.face,
        level: finest,
        i: p.i << shift,
        j: p.j << shift,
    })
}

/// One fine level laid around an anchor: its cells, truncated to capacity
/// nearest first, and the radius it is complete to.
pub(crate) struct Band {
    pub(crate) cells: Vec<LocalCell>,
    /// Metres from the anchor this level is resident AND complete to.
    complete_m: f32,
    /// The angular radius the level is complete to, band plus walk, or less
    /// where capacity truncated it. Only the finest level's is kept.
    radius: f32,
    /// The ring the records span round the anchor, metres: inner and outer.
    ring: [f32; 2],
}

/// Lay fine level `fine_levels()[k]` as a band from just inside the next finer
/// band's radius to just outside its own, plus the regeneration distance, so
/// the live bands stay resident as the player walks. The radii are the live
/// ones (`live_bands_m`); a band that is not live is not laid at all. Over
/// capacity, the farthest cells are dropped, never the nearest.
///
/// `cover` is a ring, metres round `anchor`, the records must also span: the
/// part of this level the partition being replaced draws (`cover_ring`), so a
/// landing can cross-fade from it (`detail-fade`).
pub(crate) fn lay_band(
    k: usize,
    anchor: Vec3,
    live: &[f32; 4],
    regen: f32,
    cover: Option<[f32; 2]>,
    width: f32,
) -> Band {
    if live[k] <= 0.0 {
        return Band {
            cells: Vec::new(),
            complete_m: 0.0,
            radius: 0.0,
            ring: [0.0; 2],
        };
    }
    let level = fine_levels()[k];
    let mut lattice = Lattice::default();
    let margin = regen + 3.0 * tile_width_m(level);
    // The coarser level is drawn inward to the finer band's cross-fade ring
    // (`distance-lod-fade`): from the ring's inner edge, `width` of the band
    // inside its outer one.
    let mut inner = if k + 1 < fine_levels().len() {
        (live[k + 1] * (1.0 - width) - margin).max(0.0)
    } else {
        0.0
    };
    let mut outer = live[k] + margin;
    if let Some([cover_inner, cover_outer]) = cover {
        inner = inner.min(cover_inner);
        outer = outer.max(cover_outer);
    }
    let mut cells = lattice.cells_in_band(
        level,
        anchor,
        inner / planet_radius(),
        outer / planet_radius(),
    );
    let mut complete_m = live[k];
    let mut radius = (live[k] + regen) / planet_radius();
    let mut ring = [inner, outer];
    if cells.len() > FINE_CAPACITY as usize {
        warn!(
            "level {level} band holds {} cells over a capacity of {FINE_CAPACITY}; dropping the farthest",
            cells.len()
        );
        let mut order: Vec<usize> = (0..cells.len()).collect();
        order.sort_by(|&a, &b| {
            cells[b]
                .cell
                .direction
                .dot(anchor)
                .total_cmp(&cells[a].cell.direction.dot(anchor))
        });
        let mut remap = vec![usize::MAX; cells.len()];
        for (new, &old) in order.iter().take(FINE_CAPACITY as usize).enumerate() {
            remap[old] = new;
        }
        let mut kept: Vec<LocalCell> = Vec::with_capacity(FINE_CAPACITY as usize);
        let mut taken: Vec<Option<LocalCell>> = cells.into_iter().map(Some).collect();
        for &old in order.iter().take(FINE_CAPACITY as usize) {
            let mut cell = taken[old].take().expect("each cell is taken once");
            for n in &mut cell.cell.neighbors {
                *n = if *n == usize::MAX {
                    usize::MAX
                } else {
                    remap[*n]
                };
            }
            kept.push(cell);
        }
        cells = kept;
        // The band was cut short, so the level is complete only inside the
        // farthest cell it kept, less its own ring. Report that rather than
        // the nominal band, or the level above would hide tiles out to a
        // radius this one does not reach.
        let farthest = cells.last().map_or(0.0, |c| {
            c.cell.direction.dot(anchor).clamp(-1.0, 1.0).acos()
        });
        let reach = (farthest * planet_radius() - 2.0 * tile_width_m(level)).max(0.0);
        complete_m = complete_m.min(reach);
        // The records reach this far whatever the band: a ring widened to
        // cover a replaced partition may lose only its widening.
        ring[1] = ring[1].min(reach);
        radius = radius
            .min(farthest - 2.0 * tile_width_m(level) / planet_radius())
            .max(0.0);
    }
    Band {
        cells,
        complete_m,
        radius,
        ring,
    }
}

/// The floor rule for fine level `k`, once every finer level's complete
/// radius is settled: a side reads a floor where its neighbour is inside the
/// next finer level's complete radius, and two of this level's tiles past it
/// cover the one approximation, which is that the shader finds the neighbour
/// by reflecting the centre through the edge midpoint rather than knowing it.
/// A wall reads the fine floor wherever its neighbour may be drawn finer
/// round a fade centre up to `fit` from the anchor (`distance-lod-fade`).
fn floor_rule(
    k: usize,
    anchor: Vec3,
    complete: &[f32; 4],
    fit: f32,
    replacing: Option<&Replaced>,
) -> FloorRule {
    if k + 1 >= fine_levels().len() {
        return FloorRule::None;
    }
    let guard = 2.0 * tile_width_m(fine_levels()[k]);
    FloorRule::Within {
        anchor,
        cos: ((complete[k + 1] + fit + guard) / planet_radius()).cos(),
        also: replacing
            .filter(|old| old.complete[k + 1] > 0.0)
            .map(|old| {
                (
                    old.anchor,
                    ((old.complete[k + 1] + old.fit_m + guard) / planet_radius()).cos(),
                )
            }),
    }
}

/// How far the fade centre may stand from the anchor with every level's
/// cross-fade ring still held by the records (`distance-lod-fade`): level `k`
/// is drawn out to its band and in to the finer band's ring, so the centre
/// may move by the least slack of either against the records' rings.
///
/// Each level's slack is capped at its own margin (`regen` and three of its
/// tiles). Records widened to hold a replaced partition hold THAT partition;
/// counted as slack for the new centre, the fit carried the last set's into
/// the next set's widening, and the rings grew landing by landing until
/// capacity cut them: builds four times as long, and the finest level late
/// wherever the camera went (`distance-lod-fade`, "A runaway fit").
fn fit_of(complete: &[f32; 4], rings: &[[f32; 2]; 4], width: f32, regen: f32) -> f32 {
    let mut fit = f32::INFINITY;
    for (k, &level) in fine_levels().iter().enumerate() {
        if complete[k] <= 0.0 {
            continue;
        }
        fit = fit.min(regen + 3.0 * tile_width_m(level));
        fit = fit.min(rings[k][1] - complete[k]);
        if k + 1 < fine_levels().len() && complete[k + 1] > 0.0 && rings[k][0] > 0.0 {
            fit = fit.min(complete[k + 1] * (1.0 - width) - rings[k][0]);
        }
    }
    if fit.is_finite() { fit.max(0.0) } else { 0.0 }
}

/// The partition a new set replaces, which its landing cross-fades from
/// (`detail-fade`): the resident set's anchor and complete radii, metres.
#[derive(Clone, Copy, Debug)]
pub struct Replaced {
    pub anchor: Vec3,
    pub complete: [f32; 4],
    /// Its cross-fade ring's share of each band, and how far its fade centre
    /// could stand from its anchor (`distance-lod-fade`).
    pub width: f32,
    pub fit_m: f32,
}

/// The ring, metres round `anchor`, that level `k`'s records must span for
/// a landing to cross-fade from `old`: where `old` draws level `k` (between
/// its complete radii of `k + 1` and `k`), moved by the distance between the
/// two anchors. A metre over `fade_covered`'s rounding slack, so a set laid
/// to it passes that check by construction. `None` where `old` does not draw
/// level `k`.
fn cover_ring(k: usize, anchor: Vec3, old: &Replaced, regen: f32) -> Option<[f32; 2]> {
    const OVER_SLACK_M: f32 = 1.0;
    let outer = old.complete[k];
    if outer <= 0.0 {
        return None;
    }
    // Round its fade centre, which stood up to its fit from its anchor, and
    // inward to its finer band's cross-fade ring (`distance-lod-fade`); but no
    // further than the level's own margin. Uncapped, a slow build moved the
    // anchor further, which widened the next set, which built slower still;
    // past the margin section 4's fallback draws the new partition whole.
    let margin = regen + 3.0 * tile_width_m(fine_levels()[k]);
    let d =
        (old.anchor.dot(anchor).clamp(-1.0, 1.0).acos() * planet_radius() + old.fit_m).min(margin);
    let inner = if k + 1 < fine_levels().len() {
        old.complete[k + 1] * (1.0 - old.width)
    } else {
        0.0
    };
    Some([
        (inner - d - OVER_SLACK_M).max(0.0),
        outer + d + OVER_SLACK_M,
    ])
}

/// Whether the set `new` holds every cell the partition `old` draws: what the
/// cover (`cover_ring`) is laid to pass. Level `k` of `old` is drawn between
/// the complete radii of `k + 1` and `k` round its anchor; the new records of
/// level `k` are a ring round the new anchor (`FineSet::rings`). With the
/// anchors `d` apart, the old ring must lie inside the new. Returns the first
/// level that does not, and by how far.
///
/// Nothing at run time asks it since `two-set-dissolve`: a landing's dissolve
/// draws the old partition from the old set's own records, which hold it
/// whatever the new set holds. It stays as the cover's test until the cover
/// itself retires (that change's task 5.2).
#[cfg(test)]
const FADE_SLACK_M: f32 = 0.5;

#[cfg(test)]
pub fn fade_covered(old: &LodParams, new: &FineSet) -> Result<(), String> {
    let radius = |cos: f32| {
        if cos <= 1.0 {
            cos.clamp(-1.0, 1.0).acos() * planet_radius()
        } else {
            0.0
        }
    };
    let d = old.player.dot(new.anchor).clamp(-1.0, 1.0).acos() * planet_radius();
    for (k, &level) in fine_levels().iter().enumerate() {
        let old_outer = radius(old.bands[k]);
        if old_outer <= 0.0 {
            continue;
        }
        let old_inner = if k + 1 < fine_levels().len() {
            radius(old.bands[k + 1])
        } else {
            0.0
        };
        let [new_inner, new_outer] = new.rings[k];
        let need_outer = old_outer + d;
        let need_inner = (old_inner - d).max(0.0);
        // Half a metre of rounding: a band edge and the ring laid from it are
        // the same number computed twice.
        if need_outer > new_outer + FADE_SLACK_M {
            return Err(format!(
                "level {level}: the old band reaches {need_outer:.0} m from the new anchor, the new records {new_outer:.0} m"
            ));
        }
        if need_inner + FADE_SLACK_M < new_inner {
            return Err(format!(
                "level {level}: the old band starts {need_inner:.0} m from the new anchor, the new records {new_inner:.0} m"
            ));
        }
    }
    Ok(())
}

/// Threads a rebuild may use: every core. The rebuild is what the player is
/// waiting on, and a core it leaves idle is a longer wait on ground that
/// cannot be dug.
pub(crate) fn build_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// Threads a rebuild may use while the player is PLAYING, not waiting: a
/// quarter of the cores. On every core the rebuild starved the main thread:
/// measured on the far-side tour (8 cores, 1440x900), frames over 16.7 ms fell
/// from 195 to 3 and p99.9 from 47.5 ms to 5.6 ms at two threads
/// (`far-side-flight`). A forced rebuild, which the player is waiting on,
/// still takes every core.
pub(crate) fn background_threads() -> usize {
    (build_threads() / 4).max(1)
}

/// Generate every fine level for an anchor on the ground, on every core.
/// Its bands have no cross-fade ring (a width of 0); the game's own sets take
/// `lod_fade_width` through `generate_fine_live`.
#[cfg(test)]
pub fn generate_fine(anchor: Vec3, columns: &ColumnSettings, edits: &Edits) -> FineSet {
    generate_fine_live(
        anchor,
        band_m(),
        REGEN_DISTANCE_M,
        columns,
        edits,
        build_threads(),
        None,
        0.0,
    )
}

/// Generate the fine levels live at `live` (`live_bands_m` for the player's
/// height) around an anchor, on `threads` threads. A band that is not live is
/// not built.
#[allow(clippy::too_many_arguments)]
pub fn generate_fine_live(
    anchor: Vec3,
    live: [f32; 4],
    regen: f32,
    columns: &ColumnSettings,
    edits: &Edits,
    threads: usize,
    replacing: Option<Replaced>,
    width: f32,
) -> FineSet {
    generate_fine_live_on(
        anchor, live, regen, columns, edits, threads, replacing, width,
    )
}

/// Generate every fine level for an anchor on the ground on `threads` threads.
#[cfg(test)]
pub(crate) fn generate_fine_on(
    anchor: Vec3,
    columns: &ColumnSettings,
    edits: &Edits,
    threads: usize,
) -> FineSet {
    generate_fine_live_on(
        anchor,
        band_m(),
        REGEN_DISTANCE_M,
        columns,
        edits,
        threads,
        None,
        0.0,
    )
}

/// Generate the live fine levels on `threads` threads. The output does not
/// depend on the count: a band is laid by its own lattice, and a record is a
/// pure function of its cell whichever memo it was built with, so the parallel
/// set is the serial one byte for byte, and a test holds it to that.
#[allow(clippy::too_many_arguments)]
pub(crate) fn generate_fine_live_on(
    anchor: Vec3,
    live: [f32; 4],
    regen: f32,
    columns: &ColumnSettings,
    edits: &Edits,
    threads: usize,
    replacing: Option<Replaced>,
    width: f32,
) -> FineSet {
    let anchor = anchor.normalize_or(Vec3::Y);
    let threads = threads.max(1);
    // The bands first, all four, because a coarse level's floors depend on
    // how far the next finer level is complete to, and truncation decides
    // that.
    // Each ring also spans what the replaced partition draws, so the landing
    // can cross-fade from it (`detail-fade` design section 3).
    let cover = |k: usize| {
        replacing
            .as_ref()
            .and_then(|old| cover_ring(k, anchor, old, regen))
    };
    let bands: Vec<Band> = if threads > 1 {
        // `threads` threads, the bands dealt round them: one thread a band
        // took four cores where the playing build may take two
        // (`play-slowdown`).
        let ways = threads.min(fine_levels().len());
        let mut laid: Vec<Option<Band>> = (0..fine_levels().len()).map(|_| None).collect();
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..ways)
                .map(|t| {
                    let mine: Vec<(usize, Option<[f32; 2]>)> = (t..fine_levels().len())
                        .step_by(ways)
                        .map(|k| (k, cover(k)))
                        .collect();
                    let live = &live;
                    scope.spawn(super::terrain::carry(move || {
                        mine.into_iter()
                            .map(|(k, cover)| (k, lay_band(k, anchor, live, regen, cover, width)))
                            .collect::<Vec<_>>()
                    }))
                })
                .collect();
            for handle in handles {
                for (k, band) in handle.join().expect("a band laid") {
                    laid[k] = Some(band);
                }
            }
        });
        laid.into_iter()
            .map(|b| b.expect("every band laid"))
            .collect()
    } else {
        (0..fine_levels().len())
            .map(|k| lay_band(k, anchor, &live, regen, cover(k), width))
            .collect()
    };
    let complete: [f32; 4] = std::array::from_fn(|k| bands[k].complete_m);
    let rings: [[f32; 2]; 4] = std::array::from_fn(|k| bands[k].ring);
    let fit_m = fit_of(&complete, &rings, width, regen);
    let finest_radius = bands[3].radius;
    // Then the records, cut into chunks the threads take in turn. Each chunk
    // has its own height memo, which costs some sharing across chunk edges
    // and buys no locks.
    let total: usize = bands.iter().map(|band| band.cells.len()).sum();
    let chunk = (total / (threads * 4)).max(256);
    let jobs: Vec<(usize, Range<usize>)> = bands
        .iter()
        .enumerate()
        .flat_map(|(k, band)| {
            let len = band.cells.len();
            (0..len)
                .step_by(chunk)
                .map(move |start| (k, start..(start + chunk).min(len)))
        })
        .collect();
    let build = |(k, range): &(usize, Range<usize>)| -> Vec<GpuCell> {
        let level = fine_levels()[*k];
        let rule = floor_rule(*k, anchor, &complete, fit_m, replacing.as_ref());
        let mut heights = Heights::default();
        bands[*k].cells[range.clone()]
            .iter()
            .map(|local| {
                record(
                    CellSource {
                        direction: local.cell.direction,
                        corners: &local.cell.corners,
                        neighbor_directions: &local.neighbor_directions,
                        level,
                        owners: local.owners,
                        id: stable_id(local),
                        tree: tree_id(local),
                        key: exact_key(local),
                    },
                    &mut heights,
                    rule,
                )
            })
            .collect()
    };
    let built: Vec<Vec<GpuCell>> = if threads > 1 {
        let next = AtomicUsize::new(0);
        let done: Vec<Mutex<Vec<GpuCell>>> = jobs.iter().map(|_| Mutex::default()).collect();
        std::thread::scope(|scope| {
            for _ in 0..threads.min(jobs.len()) {
                scope.spawn(super::terrain::carry(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(work) = jobs.get(index) else {
                            break;
                        };
                        *done[index].lock().expect("one writer per job") = build(work);
                    }
                }));
            }
        });
        done.into_iter()
            .map(|slot| slot.into_inner().expect("one writer per job"))
            .collect()
    } else {
        jobs.iter().map(build).collect()
    };
    let mut levels: [Vec<GpuCell>; 4] = Default::default();
    for ((k, _), records) in jobs.iter().zip(built) {
        levels[*k].extend(records);
    }
    let finest_neighbors: Vec<[u32; 6]> = bands[3]
        .cells
        .iter()
        .map(|local| {
            let mut ids = [u32::MAX; 6];
            for (id, &n) in ids.iter_mut().zip(&local.cell.neighbors) {
                *id = if n == usize::MAX { u32::MAX } else { n as u32 };
            }
            ids
        })
        .collect();
    // The column tier, last, because it stamps each finest record with its own
    // slot: the tier and the records it is read through are one artifact and
    // are built on one task.
    let tier = column::build(anchor, &mut levels[3], &finest_neighbors, columns, edits);
    let river = std::sync::Arc::new(crate::river_band::build(
        anchor,
        &levels[3],
        &finest_neighbors,
        &tier,
        columns,
        edits,
    ));
    let columns = tier;
    let finest_index = std::sync::OnceLock::new();
    let _ = finest_index.set(levels_index(&levels[3]));
    let finest_grid = std::sync::OnceLock::new();
    let _ = finest_grid.set(std::sync::Arc::new(near_grid(&levels[3])));
    FineSet {
        anchor,
        levels: levels.map(Arc::new),
        finest_neighbors,
        finest_radius,
        complete,
        live,
        regen,
        rings,
        width,
        fit_m,
        columns,
        river,
        // Built here, on the set's own task, not on the frame that first asks.
        finest_index,
        finest_grid,
    }
}

/// The finest records by 16 m cells (`FineSet::finest_near`). Built on the
/// set's own task (run 10: built on the first frame that asked, it cost
/// `dig_and_place` 25-35 ms each time the walker's ground loaded anew).
fn near_grid(records: &[GpuCell]) -> HashMap<[i32; 3], Vec<u32>> {
    let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::default();
    for (i, r) in records.iter().enumerate() {
        if let Some(d) = Vec3::from_slice(&r.direction_height[..3]).try_normalize() {
            grid.entry(near_bucket(d * planet_radius()))
                .or_default()
                .push(i as u32);
        }
    }
    grid
}

/// A point's cell of the near grid.
fn near_bucket(p: Vec3) -> [i32; 3] {
    let c = (p / NEAR_GRID_M).floor();
    [c.x as i32, c.y as i32, c.z as i32]
}

/// The finest records by cell key.
fn levels_index(records: &[GpuCell]) -> HashMap<u32, usize> {
    records
        .iter()
        .enumerate()
        .map(|(i, r)| (r.key(), i))
        .collect()
}

/// The current fine set, shared with the render world by `Arc`; the version
/// says when the fine regions of the storage buffer need rewriting.
#[derive(Resource, Clone, ExtractResource)]
pub struct PlanetFine {
    pub set: Arc<FineSet>,
    pub version: u64,
}

/// Whether the lamps that burn from dusk to dawn are lit where the player is
/// (`lamps-and-lanterns` decision 1): what the field is baked with, and what
/// a fine set built now is baked with.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuskLamps {
    pub lit: bool,
}

/// The fine-set version the last dusk or dawn relight made
/// (`baked-light-ease` 7.3): the GPU blends the light field into that version
/// from the one before it, where it blends nothing else.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq, ExtractResource)]
pub struct DuskRelight {
    pub version: u64,
}

/// Light the street lamps at dusk and put them out at dawn, where the fine
/// set is anchored.
///
/// The field is re-baked when the answer changes, which is twice a day, and
/// when a fine set lands baked for the other answer, which is a set requested
/// just before the clock crossed. Nothing else about the tier changes by
/// night, so this is a relight and not a rebuild.
pub fn switch_dusk_lamps(
    sun: Option<Res<crate::sky::Sun>>,
    mut lamps: ResMut<DuskLamps>,
    fine: Option<ResMut<PlanetFine>>,
    contact: Option<ResMut<crate::planet::PlanetContact>>,
    count: Option<Res<crate::loading::FrameCount>>,
    relight: Option<ResMut<DuskRelight>>,
) {
    let (Some(sun), Some(mut fine)) = (sun, fine) else {
        return;
    };
    let lit = sun.clock.is_dusk_lit(fine.set.anchor, lamps.lit);
    if lit != lamps.lit {
        info!(
            "dusk lamps {} at hour {:.2}",
            if lit { "lit" } else { "out" },
            sun.clock.hour()
        );
        lamps.lit = lit;
    }
    if fine.set.columns.dusk() != lit {
        let started = std::time::Instant::now();
        let mut set = (*fine.set).clone();
        set.columns.set_dusk(lit);
        let relit = Arc::new(set);
        // The contact answers for the set it was built from, and a relight
        // changes only the light: without this, digging and everything lit
        // by the field stop at dusk until the next landing (decision 13).
        if let Some(mut contact) = contact {
            contact.relit(&fine.set, &relit);
        }
        fine.set = relit;
        fine.version += 1;
        // Blended in on the GPU from the field it replaces (7.3).
        if let Some(mut relight) = relight {
            relight.version = fine.version;
        }
        spent("dusk lamps: re-baking the field", started);
        // MEASUREMENT (`baked-light-ease`): when the relit field goes up.
        info!(
            "BAKED_LIGHT frame={} dusk relight lit={lit} set v{}",
            count.map_or(0, |c| c.0),
            fine.version
        );
    }
}

/// The relight an edit left for later (`FineSet::finish_edits_later`),
/// baking on the async pool.
#[derive(Default)]
pub struct EditRelighting {
    task: Option<Task<(Arc<FineSet>, FineSet)>>,
}

/// Bakes the light of an edited set off the main thread and swaps it in
/// (`river-hitches` design 7): the copy is relit and its sea re-marked on
/// the async pool, and taken only if the set is still the one it copied,
/// the way [`switch_dusk_lamps`] swaps its relit set. A set that changed
/// meanwhile (another edit, a landing) is baked again from where it stands.
pub fn relight_edits(
    fine: Option<ResMut<PlanetFine>>,
    contact: Option<ResMut<crate::planet::PlanetContact>>,
    mut baking: Local<EditRelighting>,
) {
    let Some(mut fine) = fine else {
        return;
    };
    if let Some(task) = baking.task.as_mut()
        && let Some((from, relit)) = block_on(poll_once(task))
    {
        baking.task = None;
        if Arc::ptr_eq(&from, &fine.set) {
            let relit = Arc::new(relit);
            if let Some(mut contact) = contact {
                contact.relit(&fine.set, &relit);
            }
            fine.set = relit;
            fine.version += 1;
        }
    }
    if baking.task.is_none() && fine.set.columns.light_stale() {
        let from = fine.set.clone();
        baking.task = Some(AsyncComputeTaskPool::get().spawn(async move {
            let started = std::time::Instant::now();
            let mut set = (*from).clone();
            set.finish_edits();
            // MEASUREMENT (`river-hitches` 4.4): what an edit's relight costs
            // the worker, off the frame.
            debug!(
                "EDIT_RELIGHT on the pool in {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
            (from, set)
        }));
    }
}

/// What the streaming is doing under the player, for the HUD and for the
/// error an edit logs when it finds nothing to edit. A player who has outrun
/// the fine set reads it off the screen instead of inferring it from a wall
/// that vanishes.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct NearField {
    /// The level drawing the ground under the camera; `None` is the base.
    pub level: Option<u8>,
    /// Whether the cell under the camera has a column, which is the only
    /// state in which it can be dug or built on.
    pub column: bool,
    /// Great-circle metres from the camera to the resident set's anchor.
    pub from_anchor_m: f32,
    /// Seconds the in-flight rebuild has been running, if one is.
    pub rebuild_s: Option<f32>,
    /// Columns resident in the tier.
    pub columns: usize,
}

impl NearField {
    /// One line for the HUD.
    pub fn line(&self) -> String {
        let level = self
            .level
            .map_or("L7 base".to_string(), |level| format!("L{level}"));
        let column = if self.column { "column" } else { "NO COLUMN" };
        let rebuild = self
            .rebuild_s
            .map_or(String::new(), |s| format!(" | rebuilding {s:.1} s"));
        format!(
            "underfoot {level}, {column} | {:.0} m from anchor | {} columns{rebuild}",
            self.from_anchor_m, self.columns
        )
    }
}

#[derive(Resource, Default)]
pub struct LodRefresh {
    /// The set and its contact tier, both built on the pool.
    task: Option<Task<super::tier_gpu::Landed>>,
    /// When the in-flight task was spawned.
    started: Option<std::time::Instant>,
    /// Rebuild the tier whatever the player has or has not walked.
    ///
    /// The distance rule answers "has the player left the tier", which is the
    /// only reason to rebuild while ONE world is open. Loading another changes
    /// the edits under a tier that is still standing where it was, and a load
    /// that lands a few metres from where the last one ended would otherwise
    /// keep the previous world's holes until the player walked far enough to
    /// notice.
    force: bool,
    /// The generator epoch the in-flight task was begun on
    /// (`planet::terrain_epoch`). A set begun on one planet and landing on
    /// another is not drawn: dropping a task cannot stop the threads already
    /// building it (`bigger-biomes` decision 8).
    epoch: u64,
    /// A set that finished building while the last landing's dissolve still
    /// ran: it waits for the dissolve to end (`two-set-dissolve`), because the
    /// GPU keeps two sets, the one drawn and the one it dissolves from, and a
    /// third landing would cut that short.
    held: Option<Held>,
    /// When the last set landed, on the game clock (what the render world's
    /// dissolve is timed on: `PlanetClock` is this same elapsed time).
    landed_s: Option<f32>,
    /// The edits the in-flight set is being built from: what its landing
    /// compares the save's against, to replay what was accepted while it
    /// built (`edit-pipeline` 1b). The task's own copy, shared.
    built_from: Option<Arc<Edits>>,
    /// The intro cutscene builds the next world's planet itself
    /// (`intro-cutscene` design 23t): while it does, no set is begun here,
    /// so the two never take the cores at once.
    pub paused: bool,
    /// Where the player was last frame and when: what the walker's ground
    /// velocity is measured from (`river-cache` design 14, the tier leads a
    /// moving walker).
    last_seen: Option<(Vec3, std::time::Instant)>,
    /// The player's velocity along the ground, m/s, smoothed over about a
    /// second.
    velocity: Vec3,
    /// How long the last set took to build, s.
    last_build_s: f32,
    /// Where the camera was last frame, body-local, and when: what its
    /// velocity in three dimensions is measured from (`intro-cutscene`
    /// design 41: falling counts).
    last_place: Option<(Vec3, std::time::Instant)>,
    /// The camera's velocity, body-local m/s, smoothed over a quarter second.
    velocity3: Vec3,
}

/// `intro-cutscene` design 41: where the camera will be, for a set that
/// lands a second from now and stands a second more. Written by whoever
/// knows the camera's route (the cutscene, while it visits a world): its
/// body-local place at seconds ahead, ascending. Read only while fresh, so a
/// route nobody updates any more is no route.
#[derive(Resource, Default, Clone, Debug)]
pub struct LodLookahead {
    pub route: Vec<(f32, Vec3)>,
    /// The game clock when it was written, s.
    pub written_s: f32,
}

impl LodLookahead {
    /// The route if it was written within the last `fresh_s` of `now_s`.
    pub fn fresh(&self, now_s: f32, fresh_s: f32) -> &[(f32, Vec3)] {
        if !self.route.is_empty() && (now_s - self.written_s).abs() <= fresh_s {
            &self.route
        } else {
            &[]
        }
    }
}

/// What a set asked for now must serve (`intro-cutscene` design 41).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ahead {
    /// The lowest the camera will be over the ground (at its height now
    /// above `ground`), from now to the end of the set's stand, m, >= 0.
    pub lowest_m: f32,
    /// The direction to anchor it at: the camera halfway through its stand,
    /// at most `max_lead_m` of ground from where it is now.
    pub anchor: Vec3,
    /// The direction the camera will be at when it lands.
    pub arrive: Vec3,
}

/// A camera's place `t` seconds ahead: along `route` (seconds ahead,
/// body-local place; held at its last point past its end), else on at
/// `velocity`.
fn place_ahead(now: Vec3, velocity: Vec3, route: &[(f32, Vec3)], t: f32) -> Vec3 {
    if route.is_empty() {
        return now + velocity * t;
    }
    let mut before = (0.0, now);
    for &(at, place) in route {
        if t <= at {
            let span = (at - before.0).max(1e-6);
            let k = ((t - before.0) / span).clamp(0.0, 1.0);
            return before.1.lerp(place, k);
        }
        before = (at, place);
    }
    before.1
}

/// Where a set asked for now must serve the camera at `now` (body-local,
/// over ground at radius `ground`): it lands in `latency_s` and stands
/// `stand_s` before the next can (`intro-cutscene` design 41).
pub fn look_ahead(
    now: Vec3,
    velocity: Vec3,
    route: &[(f32, Vec3)],
    ground: f32,
    latency_s: f32,
    stand_s: f32,
    max_lead_m: f32,
) -> Ahead {
    let dir = now.normalize_or(Vec3::Y);
    let until = latency_s.max(0.0) + stand_s.max(0.0);
    let mut lowest = (now.length() - ground).max(0.0);
    const STEPS: u32 = 8;
    for k in 1..=STEPS {
        let p = place_ahead(now, velocity, route, until * k as f32 / STEPS as f32);
        if p.is_finite() {
            lowest = lowest.min((p.length() - ground).max(0.0));
        }
    }
    let clamp = |p: Vec3| {
        let to = p.normalize_or(dir);
        toward(dir, to, max_lead_m.max(0.0) / planet_radius())
    };
    Ahead {
        lowest_m: lowest,
        anchor: clamp(place_ahead(
            now,
            velocity,
            route,
            latency_s.max(0.0) + 0.5 * stand_s.max(0.0),
        )),
        arrive: clamp(place_ahead(now, velocity, route, latency_s.max(0.0))),
    }
}

/// The great-circle turn from `from` toward `to`, at most `angle` radians.
fn toward(from: Vec3, to: Vec3, angle: f32) -> Vec3 {
    let between = from.dot(to).clamp(-1.0, 1.0).acos();
    if between <= angle || between < 1e-7 {
        return to;
    }
    let axis = from.cross(to).normalize_or_zero();
    if axis == Vec3::ZERO {
        return from;
    }
    Quat::from_axis_angle(axis, angle.max(0.0)) * from
}

/// A camera that moves further than this in one frame has been put
/// somewhere, not flown there: no velocity (`intro-cutscene` design 41).
const LOOKAHEAD_JUMP_M: f32 = 2_000.0;
/// A published route older than this is not followed, s.
const LOOKAHEAD_FRESH_S: f32 = 0.25;

/// A built set waiting to land (`LodRefresh::held`).
struct Held {
    set: Arc<FineSet>,
    prepared: super::contact::PreparedFine,
    /// Its bounce and lamp bake, which land with it (`baked-light-ease` 7.2).
    light: super::bounce::SetLight,
    /// Its GPU image, made on its task (`fine-set-upload` D3).
    gpu: Arc<super::tier_gpu::TierImage>,
    /// How long its build took, seconds of wall clock.
    took: f32,
    /// When it finished, on the game clock.
    built_s: f32,
}

/// How long a set that finished building at `now_s` waits before it lands:
/// until the dissolve of the set that landed at `landed_s` has run its
/// `fade_s` (`two-set-dissolve`). Zero when there is no dissolve to wait for.
pub fn hold_for(landed_s: Option<f32>, now_s: f32, fade_s: f32) -> f32 {
    landed_s.map_or(0.0, |landed| (fade_s - (now_s - landed)).max(0.0))
}

/// Where the bands are measured from: the active camera, which is at the
/// player whether walking or flying, body-local (from the planet's centre).
fn player_position(
    cameras: &Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    center: bevy::math::DVec3,
) -> Option<Vec3> {
    cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| (transform.translation().as_dvec3() - center).as_vec3())
}

impl LodRefresh {
    /// Ask for a rebuild on the next frame, whatever the player has walked.
    pub fn force(&mut self) {
        self.force = true;
    }

    /// Let go of the in-flight rebuild, if any, and ask for a fresh one: the
    /// planet under it is being replaced.
    /// A planet put in place whose first set is already round where the
    /// camera is (`intro-cutscene` design 23t): not rebuilt at once on every
    /// core, but when the camera leaves it, as any set is.
    pub fn unforce(&mut self) {
        self.force = false;
    }

    pub fn abandon(&mut self) {
        self.task = None;
        self.held = None;
        self.started = None;
        self.built_from = None;
        self.force = true;
    }

    /// Whether a set begun on `began` may be drawn on the planet as it is
    /// now: only if no switch came between.
    pub fn current(began: u64, now: u64) -> bool {
        began == now
    }

    /// How long the in-flight rebuild has been running, if one is. A set held
    /// for the last landing's dissolve is still in flight: it has not landed.
    pub fn in_flight_s(&self) -> Option<f32> {
        (self.task.is_some() || self.held.is_some())
            .then_some(self.started)
            .flatten()
            .map(|started| started.elapsed().as_secs_f32())
    }
}

/// Rebuild the fine set on the compute pool once the player has walked
/// `REGEN_DISTANCE_M` from its anchor, and swap it in, with the walker's
/// contact, when it lands. One rebuild in flight at a time.
// Eight parameters: the seven the rebuild already needed, and the save, whose
// edits a set built without would quietly undig. A struct of them would be a
// struct with one caller. The set's own light (`baked-light-ease`) comes in
// as one tuple, under Bevy's sixteen.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn refresh_lod(
    mut commands: Commands,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Res<super::PlanetRenderFrame>,
    fine: Res<PlanetFine>,
    settings: Res<ColumnSettings>,
    scatter: Res<crate::config::ScatterSettings>,
    mut refresh: ResMut<LodRefresh>,
    mut contact: ResMut<super::PlanetContact>,
    edits: Res<crate::saves::WorldSave>,
    mut near: ResMut<NearField>,
    air: Option<Res<crate::atmosphere::Air>>,
    lamps: Res<DuskLamps>,
    time: Res<Time>,
    count: Option<Res<crate::loading::FrameCount>>,
    // `baked-light-ease` 7.2: what the set's task bakes beside it, and where
    // the landing draws it.
    (sun, lighting, mut bounce, mut lamp_bake, prepared_gpu, lookahead): (
        Option<Res<crate::sky::Sun>>,
        Option<Res<crate::config::LightingSettings>>,
        ResMut<super::bounce::BounceField>,
        ResMut<super::bounce::LampBakeField>,
        Option<ResMut<super::tier_gpu::PreparedGpu>>,
        Option<Res<LodLookahead>>,
    ),
) {
    let player = player_position(&cameras, frame.center);
    let direction = player.and_then(|p| p.try_normalize());
    // The camera's velocity in three dimensions (`intro-cutscene` design
    // 41), at any speed a ship or the cutscene flies; a jump of kilometres
    // in a frame (a rebase onto another world, a teleport) is not one.
    if let Some(place) = player.filter(|p| p.is_finite()) {
        let now = std::time::Instant::now();
        if let Some((last, at)) = refresh.last_place {
            let dt = now.duration_since(at).as_secs_f32();
            if dt > 1e-4 {
                let moved = place - last;
                if moved.length() < LOOKAHEAD_JUMP_M {
                    let k = (dt / 0.25).min(1.0);
                    refresh.velocity3 = refresh.velocity3.lerp(moved / dt, k);
                } else {
                    refresh.velocity3 = Vec3::ZERO;
                }
            }
        }
        refresh.last_place = Some((place, now));
    }
    if let Some(direction) = direction {
        let now = std::time::Instant::now();
        if let Some((last, at)) = refresh.last_seen {
            let dt = now.duration_since(at).as_secs_f32();
            if dt > 1e-4 {
                let moved = (direction - last) * planet_radius();
                // Along the ground only, and a jump across a rebase or a
                // teleport is not a velocity.
                let along = (moved - direction * moved.dot(direction)) / dt;
                if along.length() < 400.0 {
                    let k = (dt / 1.0).min(1.0);
                    refresh.velocity = refresh.velocity.lerp(along, k);
                }
            }
        }
        refresh.last_seen = Some((direction, now));
    }
    if let Some(direction) = direction {
        let column = contact
            .finest_cell(direction)
            .is_some_and(|record| fine.set.columns.column(record).is_some());
        let readout = NearField {
            level: fine.set.level_at(direction),
            column,
            from_anchor_m: fine.set.metres_from_anchor(direction),
            rebuild_s: refresh.in_flight_s(),
            columns: fine.set.columns.columns.len(),
        };
        if *near != readout {
            *near = readout;
        }
    }
    if let Some(task) = refresh.task.as_mut() {
        let Some((set, prepared, light, gpu)) = block_on(poll_once(task)) else {
            return;
        };
        let took = refresh.in_flight_s().unwrap_or(0.0);
        refresh.last_build_s = took;
        refresh.task = None;
        if !LodRefresh::current(refresh.epoch, super::terrain::terrain_epoch()) {
            refresh.started = None;
            info!("fine set begun on another planet discarded after {took:.1} s");
            refresh.force = true;
            return;
        }
        refresh.held = Some(Held {
            set,
            prepared,
            light,
            gpu,
            took,
            built_s: time.elapsed_secs(),
        });
    }
    if let Some(held) = refresh.held.take() {
        // The GPU keeps the set it draws and the one the last landing
        // dissolves from; a set landing inside that dissolve waits for it to
        // end rather than cut it short (`two-set-dissolve`). At most
        // `lod_fade_s`, and only in flight: on foot sets land seconds apart.
        let now_s = time.elapsed_secs();
        if hold_for(refresh.landed_s, now_s, scatter.lod_fade_s) > 0.0 {
            refresh.held = Some(held);
            return;
        }
        let Held {
            set,
            prepared,
            light,
            gpu,
            took,
            built_s,
        } = held;
        refresh.started = None;
        let built_from = refresh.built_from.take();
        if now_s > built_s {
            info!(
                "LOD_FADE held: set {} waited {:.2} s for the last landing's dissolve",
                fine.version + 1,
                now_s - built_s
            );
        }
        let behind = direction.map_or(0.0, |d| set.metres_from_anchor(d));
        info!(
            "fine set {} landed after {took:.1} s: {} columns, the player {behind:.0} m from its anchor; river band {} cells ({} read, {} built) {} vertices in {:.0} ms",
            fine.version + 1,
            set.columns.columns.len(),
            set.river.cells,
            set.river.read,
            set.river.built,
            set.river.mesh.vertices.len(),
            set.river.ms
        );
        // MEASUREMENT (`baked-light-ease`): the frame a set's light goes up.
        info!(
            "BAKED_LIGHT frame={} set landed v{} new_anchor={}",
            count.map_or(0, |c| c.0),
            fine.version + 1,
            set.anchor.distance(fine.set.anchor) > 1e-3
        );
        let timer = std::time::Instant::now();
        // What was accepted while it built goes into it before it is drawn
        // (`edit-pipeline` 1b): a lamp placed during the build is in the save
        // and the set standing, and would otherwise go out as this one lands.
        let (set, prepared) = match built_from {
            Some(built) if built.revision() != edits.edits.revision() => {
                let mut owned = (*set).clone();
                let replayed = owned.replay(&built, &edits.edits);
                if replayed == 0 {
                    (set, Some(prepared))
                } else {
                    info!(
                        "fine set {} replayed {replayed} cells edited while it was built",
                        fine.version + 1
                    );
                    (Arc::new(owned), None)
                }
            }
            _ => (set, Some(prepared)),
        };
        match prepared {
            Some(prepared) => contact.set_prepared(prepared),
            // Built for the set before the replay, which is not this one.
            None => contact.set_fine(&set),
        }
        // Every saved change is in what lands, or the log says which is not.
        let checked = std::time::Instant::now();
        report_missing_edits(&set, &edits.edits, "landing a rebuilt fine set");
        spent("landing: checking the edits", checked);
        // Its bounce and lamp bake go up in the same frame as its records
        // (`baked-light-ease` 7.2): no frame without them.
        super::bounce::publish_with_set(
            light,
            fine.version + 1,
            set.anchor,
            now_s,
            &mut bounce,
            &mut lamp_bake,
        );
        // Its GPU image, for `tier_gpu::pack_fine_gpu` at the end of this
        // frame: as it is, or, where edits were replayed into the set, as
        // the base the replayed set is diffed against.
        if let Some(mut prepared_gpu) = prepared_gpu {
            prepared_gpu.0 = Some(gpu);
        }
        // The cells whose drawn record this landing changes (the column
        // tier's, entering or leaving it) dissolve with the rest
        // (`lod-handover`).
        let handing = std::time::Instant::now();
        let cells = super::handover::handover(&fine.set, &set, FINE_CAPACITY as usize);
        debug!(
            "LOD_HANDOVER set {}: {} cells handed over in {:.2} ms",
            fine.version + 1,
            cells.len(),
            handing.elapsed().as_secs_f64() * 1e3
        );
        commands.insert_resource(super::handover::LodHandover {
            version: fine.version + 1,
            cells: Arc::new(cells),
        });
        commands.insert_resource(PlanetFine {
            set,
            version: fine.version + 1,
        });
        refresh.landed_s = Some(now_s);
        spent("landing: contact tier", timer);
        return;
    }
    let (Some(player), Some(direction)) = (player, direction) else {
        return;
    };
    // The bands as the player can use them from where they are: from high up
    // the finest are not live at all, and nothing is built for them.
    let ground = super::terrain::terrain_radius(direction);
    // A set asked for now lands after the last landing's dissolve and its own
    // build, and stands one dissolve before the next can land: it is laid for
    // the lowest the camera will be over that time, round where it will be
    // (`intro-cutscene` design 41). On foot this is where the player is.
    let now_s = time.elapsed_secs();
    let latency = hold_for(refresh.landed_s, now_s, scatter.lod_fade_s)
        + refresh.last_build_s.clamp(0.1, 1.5);
    let route = lookahead
        .as_deref()
        .map_or(&[][..], |l| l.fresh(now_s, LOOKAHEAD_FRESH_S));
    let reach = settings.reach_m.max(0.0);
    let lead_m = regen_m(player.length() - ground)
        .max(reach * 0.5)
        .max(band_m()[1] * 0.5);
    let ahead = look_ahead(
        player,
        refresh.velocity3,
        route,
        ground,
        latency,
        scatter.lod_fade_s,
        lead_m,
    );
    let live = live_bands_m(ground + ahead.lowest_m, ground);
    let regen = regen_m(player.length() - ground);
    // Past the coarsest band by a margin, so hovering at the edge does not
    // swap an empty set in and out.
    let clear_of_all = ahead.lowest_m > band_m()[0] * 1.05;
    let moved = fine.set.metres_from_anchor(direction);
    // How far from the standing set's anchor the camera will be when the next
    // set could land: a set is asked for when either outruns it.
    let moved_ahead = moved.max(fine.set.metres_from_anchor(ahead.arrive));
    // A rebuild the player is not waiting on waits for the atmosphere's step
    // to finish; see `advance_air`.
    let air_busy = air.is_some_and(|air| air.stepping());
    // INSTRUMENT (`river-cache` design 14): `PBD_HOLD_SET=<n>` builds no set
    // after version n, so a walker can be watched outside the tier.
    let held_set = std::env::var("PBD_HOLD_SET")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|n| fine.version >= n);
    // And early enough that it lands before the walker reaches the tier's
    // edge: at its speed, the last set's build time on, it would be within
    // 15 m of it (`river-cache` design 14). Past the tier there is no water
    // physics and no live rule, so a walker who outruns it walks a river's
    // bed under its water.
    let outrunning_tier = reach > 0.0
        && moved + refresh.velocity.length() * refresh.last_build_s.max(1.0) > reach - 15.0;
    if !held_set
        && !refresh.paused
        && (refresh.force
            || (!air_busy
                && (fine.set.outrun(&live, moved_ahead, clear_of_all) || outrunning_tier)))
    {
        let threads = if refresh.force {
            build_threads()
        } else {
            background_threads()
        };
        refresh.force = false;
        let settings = settings.clone();
        // The edits travel WITH the task: the tier is rebuilt off the pool and
        // a set built without them would quietly undig every hole the moment
        // the player walked far enough.
        let timer = std::time::Instant::now();
        let made = Arc::new(edits.edits.clone());
        refresh.built_from = Some(made.clone());
        spent("request: cloning the edits", timer);
        let replacing = fine.set.replaced();
        let width = scatter.lod_fade_width;
        info!(
            "fine set requested: {:.0} m above the ground, live bands {:.0?} m, {moved:.0} m from the anchor, {threads} threads; laid for {:.0} m up, {:.0} m ahead, {:.1} s out{}",
            player.length() - ground,
            live,
            ahead.lowest_m,
            ahead.anchor.dot(direction).clamp(-1.0, 1.0).acos() * planet_radius(),
            latency,
            if route.is_empty() {
                ""
            } else {
                " on the route"
            }
        );
        refresh.started = Some(std::time::Instant::now());
        refresh.epoch = super::terrain::terrain_epoch();
        // Baked for the lamps as they are now, off the frame; a set that lands
        // after the clock crossed is re-baked by `switch_dusk_lamps`.
        let dusk = lamps.lit;
        // And with its own light: the bounce for the sun as it is now (it
        // moves a fraction of a degree in a build) and the lamps.
        let bake_sun = lighting
            .as_ref()
            .is_some_and(|l| l.bounce_on())
            .then(|| sun.as_ref().map(|s| s.direction()))
            .flatten();
        let bake_lamps = lighting.as_ref().is_some_and(|l| l.lamp_bake_on());
        let reach_m = super::tier_gpu::reach_m(lighting.as_deref());
        // Where the camera will be halfway through the set's stand: on foot
        // a few metres ahead of the walker (`river-cache` design 14), in
        // flight or the cutscene up to half the second band ahead.
        let anchor = ahead.anchor;
        refresh.task = Some(AsyncComputeTaskPool::get().spawn(async move {
            let mut set = generate_fine_live(
                anchor,
                live,
                regen,
                &settings,
                &made,
                threads,
                Some(replacing),
                width,
            );
            set.columns.set_dusk(dusk);
            let light =
                super::bounce::bake_with_set(&set.columns, set.anchor, bake_sun, bake_lamps);
            let set = Arc::new(set);
            let prepared = super::PlanetContact::prepare_fine(&set);
            // What the GPU reads of it, packed here rather than on the
            // render thread when it lands (`fine-set-upload` D3).
            let gpu = Arc::new(super::tier_gpu::TierImage::build(set.clone(), reach_m));
            (set, prepared, light, gpu)
        }));
    }
}

/// Log, at `error!`, every saved change `set` does not hold
/// ([`FineSet::missing_edits`]) as `REMOVED <saved> at cell C layer L by
/// <what>`, with what is there instead. Nothing should ever be listed: a
/// change lost without an author is a bug in `what`. Returns how many.
pub fn report_missing_edits(set: &FineSet, edits: &Edits, what: &str) -> usize {
    let missing = set.missing_edits(edits);
    for &(cell, layer, saved, held) in missing.iter().take(20) {
        error!(
            "REMOVED {saved:?} at cell {cell} layer {layer} by {what}, with no author: \
             the save holds {saved:?}, the set {held:?}"
        );
    }
    if missing.len() > 20 {
        error!(
            "REMOVED {} more saved changes by {what}; the first 20 are above",
            missing.len() - 20
        );
    }
    missing.len()
}

/// MEASUREMENT (`far-side-flight`, the walk's spikes): log a main-thread step
/// that took over 2 ms, with what it was.
pub(crate) fn spent(what: &str, since: std::time::Instant) {
    let ms = since.elapsed().as_secs_f64() * 1000.0;
    if ms > 2.0 {
        info!("SPENT {ms:.1} ms {what}");
    }
}

/// Per-view LOD inputs the compute and surface shaders read.
#[derive(Clone, Copy, Debug)]
pub struct LodParams {
    pub player: Vec3,
    pub bands: Vec4,
    /// The cosine of each band's cross-fade ring's inner edge, `width` of the
    /// band inside its outer one (`distance-lod-fade`); as `bands` where the
    /// width is 0, and 2 for a band not laid.
    pub bands_in: Vec4,
    /// How far, metres, the fade centre may stand from `player` (the anchor).
    pub fit_m: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `intro-cutscene` design 41: a camera falling 6 km in 4 s has its set
    /// laid for the ground it is falling to, round where it is going; on
    /// the cutscene's route the same; a still camera is laid where it is.
    #[test]
    fn lookahead_lays_the_set_for_where_the_camera_falls_to() {
        let ground = planet_radius() + 10.0;
        let up = Vec3::Y;
        let along = Vec3::X;
        let now = up * (ground + 1_500.0);
        // Falling 900 m/s and crossing 300 m/s: in 2 s it would be under
        // ground, and the set is laid for the ground itself.
        let falling = -up * 900.0 + along * 300.0;
        let a = look_ahead(now, falling, &[], ground, 1.0, 1.0, 450.0);
        assert!(a.lowest_m < 1.0, "laid for {} m up", a.lowest_m);
        let lead = a.anchor.angle_between(up) * planet_radius();
        assert!((300.0..=451.0).contains(&lead), "anchored {lead} m ahead");
        assert!(a.anchor.dot(along) > 0.0, "ahead, not behind");
        // Bands laid for that height are the ground's whole bands.
        let live = live_bands_m(ground + a.lowest_m, ground);
        assert!(live[3] > band_m()[3] * 0.95, "{live:?}");
        // The same descent as a route: the cutscene's published places.
        let route: Vec<(f32, Vec3)> = (1..=8)
            .map(|k| {
                let t = 0.25 * k as f32;
                (t, up * (ground + (1_500.0 - 700.0 * t).max(80.0)))
            })
            .collect();
        let r = look_ahead(now, Vec3::ZERO, &route, ground, 1.0, 1.0, 450.0);
        assert!(
            (r.lowest_m - 100.0).abs() < 1.0,
            "laid for {} m up",
            r.lowest_m
        );
        // Still: where it is, as high as it is.
        let s = look_ahead(now, Vec3::ZERO, &[], ground, 1.0, 1.0, 450.0);
        assert!(
            (s.lowest_m - 1_500.0).abs() < 0.5
                && s.anchor.angle_between(up) * planet_radius() < 3.0
        );
        // Climbing: laid for where it is now, the lowest it will be.
        let c = look_ahead(now, up * 500.0, &[], ground, 1.0, 1.0, 450.0);
        assert!((c.lowest_m - 1_500.0).abs() < 0.5);
    }

    /// A route past its end holds its last place, and one not refreshed is
    /// no route at all.
    #[test]
    fn lookahead_route_holds_its_end_and_goes_stale() {
        let ground = planet_radius();
        let now = Vec3::Y * (ground + 500.0);
        let route = vec![(0.5, Vec3::Y * (ground + 200.0))];
        assert_eq!(place_ahead(now, Vec3::ZERO, &route, 3.0), route[0].1);
        let mid = place_ahead(now, Vec3::ZERO, &route, 0.25);
        assert!((mid.length() - (ground + 350.0)).abs() < 0.5);
        let ahead = LodLookahead {
            route: route.clone(),
            written_s: 10.0,
        };
        assert_eq!(ahead.fresh(10.1, 0.25).len(), 1);
        assert!(ahead.fresh(11.0, 0.25).is_empty());
    }

    /// On the ground the live bands are the nominal ones; from height they
    /// shrink by the slant distance, level 11 is gone from 300 m up and every
    /// fine band from 2,400 m (`far-side-flight`).
    #[test]
    fn bands_are_measured_from_the_players_height() {
        let ground = planet_radius() + 12.0;
        let on_ground = live_bands_m(ground, ground);
        for k in 0..4 {
            assert!((on_ground[k] - band_m()[k]).abs() < 0.01, "{on_ground:?}");
        }
        let at = |h: f32| live_bands_m(ground + h, ground);
        let low = at(250.0);
        assert!(
            low[3] > 0.0 && low[3] < 170.0,
            "level 11 at 250 m: {}",
            low[3]
        );
        assert_eq!(at(300.0)[3], 0.0, "no level 11 from 300 m up");
        // From a kilometre up the coarsest band reaches 1,999 m on this curved
        // 4.8 km world (the triangle through the centre), not a flat 2,182 m.
        let km = at(1_000.0);
        assert!((km[0] - 1_999.0).abs() < 2.0 && km[2] == 0.0, "{km:?}");
        assert_eq!(at(2_400.0), [0.0; 4], "no fine band from 2,400 m up");
        let mut previous = on_ground;
        for h in [10.0, 100.0, 400.0, 900.0, 1_500.0, 2_300.0] {
            let now = at(h);
            for k in 0..4 {
                assert!(
                    now[k] <= previous[k],
                    "bands only shrink as the player climbs"
                );
            }
            previous = now;
        }
    }

    /// The rebuild rule: the walk's 40 m on the ground; a band that turns live
    /// and was not laid forces a rebuild; a set seen from above every band is
    /// swapped for an empty one.
    #[test]
    fn a_set_is_outrun_by_distance_or_by_a_band_turning_live() {
        let anchor = Vec3::Y;
        let set = super::near_field_tests::set_with_bands(anchor, band_m());
        assert!(!set.outrun(&band_m(), REGEN_DISTANCE_M - 1.0, false));
        assert!(set.outrun(&band_m(), REGEN_DISTANCE_M + 1.0, false));
        let mut aloft = super::near_field_tests::set_with_bands(anchor, band_m());
        aloft.live = [2_000.0, 600.0, 0.0, 0.0];
        assert!(
            aloft.outrun(&[2_000.0, 600.0, 500.0, 0.0], 0.0, false),
            "level 10 turned live"
        );
        assert!(!aloft.outrun(&[0.0; 4], 0.0, false));
        assert!(
            aloft.outrun(&[0.0; 4], 0.0, true),
            "high above: replaced by an empty set"
        );
        let mut empty = super::near_field_tests::set_with_bands(anchor, [0.0; 4]);
        empty.live = [0.0; 4];
        assert!(
            !empty.outrun(&[0.0; 4], 10_000.0, true),
            "an empty set is never rebuilt aloft"
        );
    }

    /// A set requested from above the finest band lays no finest level and no
    /// columns, and whatever it lays still serves as a set.
    #[test]
    fn a_set_built_from_altitude_has_no_finest_level() {
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let ground = super::super::terrain::terrain_radius(anchor);
        let live = live_bands_m(ground + 800.0, ground);
        assert_eq!(live[3], 0.0);
        let set = generate_fine_live_on(
            anchor,
            live,
            regen_m(800.0),
            &ColumnSettings::default(),
            &Edits::default(),
            2,
            None,
            0.0,
        );
        assert!(set.levels[3].is_empty() && set.levels[2].is_empty());
        assert!(!set.levels[0].is_empty(), "level 8 is live from 800 m");
        assert!(set.columns.columns.is_empty());
        assert_eq!(set.level_at(anchor), Some(fine_levels()[1]));
    }

    #[test]
    fn bands_halve_with_the_tile_and_stay_inside_capacity() {
        for k in 1..fine_levels().len() {
            assert_eq!(band_m()[k - 1], band_m()[k] * 2.0);
            assert!(
                (tile_width_m(fine_levels()[k - 1]) / tile_width_m(fine_levels()[k]) - 2.0).abs()
                    < 1e-5
            );
        }
        assert!(band_cos(11) > band_cos(8));
        let set = generate_fine(
            Vec3::new(0.8776, 0.4794, 0.0),
            &ColumnSettings::default(),
            &Edits::new(),
        );
        for (k, level) in set.levels.iter().enumerate() {
            assert!(!level.is_empty());
            assert!(
                level.len() <= FINE_CAPACITY as usize,
                "level {} holds {}",
                fine_levels()[k],
                level.len()
            );
            for cell in level.iter() {
                assert_eq!(cell.metadata[0] >> 8, fine_levels()[k] as u32);
                assert!([5, 6].contains(&(cell.metadata[0] & 0xff)));
                assert!(cell.direction_height[3].is_finite());
            }
        }
        assert_eq!(set.finest_neighbors.len(), set.levels[3].len());
        // The finest band is complete out past its radius plus the walk.
        let complete = set.finest_radius().cos();
        for (cell, neighbors) in set.levels[3].iter().zip(&set.finest_neighbors) {
            let direction = Vec3::from_slice(&cell.direction_height[..3]);
            if direction.dot(set.anchor) > complete {
                assert!(
                    neighbors
                        .iter()
                        .take((cell.metadata[0] & 0xff) as usize)
                        .all(|&n| n != u32::MAX)
                );
            }
        }
    }

    /// What the partition HIDES, the set must REPLACE. The shader hides a
    /// coarse tile inside `complete[k]` of the anchor and draws level k there
    /// instead, so level k has to be resident out to that radius with no gap.
    /// This is the invariant the first cut of the partition broke, by hiding
    /// around the live camera while the records sat around the anchor: a
    /// camera a few tens of metres off the anchor opened a ring of holes, and
    /// a camera flying opened a wide one, because a regeneration takes about
    /// two seconds and the player keeps moving through it.
    #[test]
    fn every_level_is_resident_out_to_the_radius_it_hides_the_coarser_one_inside() {
        let anchor = Vec3::new(0.3, 0.8, -0.5).normalize();
        let set = generate_fine(anchor, &ColumnSettings::default(), &Edits::new());
        assert_eq!(
            LodParams::of(&set).player,
            set.anchor,
            "the anchor is the set's"
        );
        let tangent = anchor.cross(Vec3::X).normalize();
        let bitangent = anchor.cross(tangent);
        for (k, level) in set.levels.iter().enumerate() {
            let tile = tile_width_m(fine_levels()[k]);
            // Just inside the radius the coarser level stops drawing at, which
            // is the last place this level has to answer for.
            let radius = (set.complete[k] * 0.995 / planet_radius()).max(0.0);
            for step in 0..24 {
                let theta = std::f32::consts::TAU * step as f32 / 24.0;
                let out = tangent * theta.cos() + bitangent * theta.sin();
                let direction = anchor * radius.cos() + out * radius.sin();
                let nearest = level
                    .iter()
                    .map(|c| Vec3::from_slice(&c.direction_height[..3]).distance(direction))
                    .fold(f32::MAX, f32::min)
                    * planet_radius();
                assert!(
                    nearest < 1.5 * tile,
                    "level {} has no record within {:.1} m of its own edge at bearing {theta:.2}: \
                     nearest {nearest:.1} m, complete to {:.0} m",
                    fine_levels()[k],
                    1.5 * tile,
                    set.complete[k]
                );
            }
        }
    }

    /// A vertex-centred fine cell has the same direction and height as the
    /// coarse cell it is centred on, which is what makes a coarse cap's
    /// height the fine neighbour's height across a band boundary.
    #[test]
    fn a_vertex_centred_fine_cell_shares_its_owners_height() {
        let set = generate_fine(
            Vec3::new(0.3, 0.8, -0.5),
            &ColumnSettings::default(),
            &Edits::new(),
        );
        let coarse: HashMap<[u32; 3], f32> = set.levels[2]
            .iter()
            .map(|c| {
                (
                    Vec3::from_slice(&c.direction_height[..3])
                        .to_array()
                        .map(f32::to_bits),
                    c.direction_height[3],
                )
            })
            .collect();
        let mut checked = 0;
        for cell in set.levels[3].iter() {
            let a = Vec3::from_slice(&cell.owner_a[..3]);
            let b = Vec3::from_slice(&cell.owner_b[..3]);
            if a == b
                && let Some(height) = coarse.get(&a.to_array().map(f32::to_bits))
            {
                assert_eq!(*height, cell.direction_height[3]);
                checked += 1;
            }
        }
        assert!(checked > 100, "{checked} shared cells checked");
    }

    /// The near grid hands back, in order, every record a full pass keeps
    /// within a reach, wherever the eye stands in the set (run 9).
    #[test]
    fn the_near_records_are_the_full_passs() {
        let anchor = Vec3::new(0.3, 0.8, -0.5).normalize();
        let set = generate_fine(anchor, &ColumnSettings::default(), &Edits::new());
        let records = set.finest_records();
        for (k, metres) in [(0usize, 7.0_f32), (97, 9.0), (1201, 13.0), (2500, 5.0)] {
            let toward = Vec3::from_slice(&records[k.min(records.len() - 1)].direction_height[..3])
                * 1.0001
                + Vec3::new(0.0, 1e-5, 0.0);
            let cos = (metres / planet_radius()).cos();
            let t = toward.normalize();
            let full: Vec<usize> = (0..records.len())
                .filter(|&i| {
                    Vec3::from_slice(&records[i].direction_height[..3])
                        .try_normalize()
                        .is_some_and(|u| u.dot(t) >= cos)
                })
                .collect();
            let near: Vec<usize> = set
                .finest_near(toward, metres)
                .into_iter()
                .filter(|&i| {
                    Vec3::from_slice(&records[i].direction_height[..3])
                        .try_normalize()
                        .is_some_and(|u| u.dot(t) >= cos)
                })
                .collect();
            assert!(!full.is_empty());
            assert_eq!(near, full, "at record {k}, {metres} m");
        }
    }
}

#[cfg(test)]
mod near_field_tests {
    use super::*;

    pub(super) fn set_with_bands(anchor: Vec3, complete: [f32; 4]) -> FineSet {
        FineSet {
            anchor,
            levels: Default::default(),
            finest_neighbors: Vec::new(),
            finest_radius: 0.0,
            complete,
            live: complete,
            regen: REGEN_DISTANCE_M,
            rings: std::array::from_fn(|k| [0.0, complete[k]]),
            width: 0.0,
            fit_m: 0.0,
            columns: ColumnTier::empty(),
            river: Default::default(),
            finest_index: Default::default(),
            finest_grid: Default::default(),
        }
    }

    fn metres_away(anchor: Vec3, metres: f32) -> Vec3 {
        let axis = anchor.any_orthonormal_vector();
        Quat::from_axis_angle(axis, metres / planet_radius()) * anchor
    }

    /// A landing cross-fades only when every cell the old partition draws is
    /// among the new records (`detail-fade`): a step inside the new rings'
    /// margin fades, one past it does not, and neither does a new set that
    /// dropped a level the old one drew.
    #[test]
    fn a_landing_fades_only_when_the_new_records_hold_the_old_partition() {
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let old = LodParams::of(&set_with_bands(anchor, [2400.0, 1200.0, 600.0, 300.0]));
        // New rings a 60 m margin wider than the bands, inner edges included.
        let mut new = set_with_bands(metres_away(anchor, 40.0), [2400.0, 1200.0, 600.0, 300.0]);
        new.rings = [
            [540.0 * 2.0 - 60.0, 2460.0],
            [540.0, 1260.0],
            [240.0, 660.0],
            [0.0, 360.0],
        ];
        assert!(fade_covered(&old, &new).is_ok());
        new.anchor = metres_away(anchor, 100.0);
        assert!(
            fade_covered(&old, &new).is_err(),
            "100 m is past a 60 m margin"
        );
        new.anchor = metres_away(anchor, 40.0);
        new.rings[3] = [0.0, 0.0];
        assert!(
            fade_covered(&old, &new).is_err(),
            "the new set lost the finest level"
        );
    }

    /// A set laid to replace another holds every cell the other draws, so its
    /// landing cross-fades (`detail-fade` design section 3): in flight, where
    /// the anchor has moved well past the rebuild margin by the time the set
    /// is requested, and where the bands have resized with height. Before
    /// this, a third to a half of a flight's landings missed by 1 to 14 m and
    /// popped. The moves stay within what the finest level's capacity can lay
    /// (about 380 m round the anchor); past it the landing pops and logs why.
    #[test]
    fn a_set_laid_to_replace_another_covers_it_for_the_fade() {
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let old_complete = [2400.0, 1200.0, 600.0, 300.0];
        let old_set = set_with_bands(anchor, old_complete);
        let old = LodParams::of(&old_set);
        let replacing = old_set.replaced();
        // The bands resized with height, the anchor moved within the walk's
        // margin: the cover holds what the bare margin cannot.
        for (moved, live) in [
            (40.0, [2000.0, 1000.0, 500.0, 250.0]),
            (40.0, [2600.0, 1300.0, 650.0, 320.0]),
        ] {
            let new_anchor = metres_away(anchor, moved);
            let rings = std::array::from_fn(|k| {
                lay_band(
                    k,
                    new_anchor,
                    &live,
                    REGEN_DISTANCE_M,
                    cover_ring(k, new_anchor, &replacing, REGEN_DISTANCE_M),
                    0.0,
                )
                .ring
            });
            let mut new = set_with_bands(new_anchor, live);
            new.rings = rings;
            assert!(
                fade_covered(&old, &new).is_ok(),
                "moved {moved} m with bands {live:?}: {:?}",
                fade_covered(&old, &new)
            );
            // Without the cover, the same landing is refused: this is the
            // pop the owner saw.
            let bare: [[f32; 2]; 4] = std::array::from_fn(|k| {
                lay_band(k, new_anchor, &live, REGEN_DISTANCE_M, None, 0.0).ring
            });
            new.rings = bare;
            assert!(
                fade_covered(&old, &new).is_err(),
                "moved {moved} m with bands {live:?} fits the bare margin"
            );
        }
        // Past the margin the cover stops at it (`distance-lod-fade`, "A
        // second loop"): a far move widens no level by more than its margin,
        // and section 4's fallback draws the new partition whole beyond.
        let far = metres_away(anchor, 400.0);
        for (k, (&level, &complete)) in fine_levels().iter().zip(&old_complete).enumerate() {
            let [_, outer] = cover_ring(k, far, &replacing, REGEN_DISTANCE_M).expect("laid");
            let margin = REGEN_DISTANCE_M + 3.0 * tile_width_m(level);
            assert!(outer <= complete + margin + 1.5, "level {k}: {outer}");
        }
    }

    /// The fade centre may stand anywhere within the fit of the anchor and
    /// every level is still held across its cross-fade ring
    /// (`distance-lod-fade`): out to its band's edge, and in to the finer
    /// band's ring's inner edge. The ring does not eat the walk: the fit is at
    /// least the rebuild margin.
    #[test]
    fn the_fade_centre_keeps_every_ring_inside_the_records() {
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        for width in [0.0, 0.15, 0.3, 0.5] {
            let bands: Vec<Band> = (0..fine_levels().len())
                .map(|k| lay_band(k, anchor, &band_m(), REGEN_DISTANCE_M, None, width))
                .collect();
            let complete: [f32; 4] = std::array::from_fn(|k| bands[k].complete_m);
            let rings: [[f32; 2]; 4] = std::array::from_fn(|k| bands[k].ring);
            let fit = fit_of(&complete, &rings, width, REGEN_DISTANCE_M);
            assert!(
                fit >= REGEN_DISTANCE_M,
                "width {width}: fit {fit} m under the walk"
            );
            for k in 0..fine_levels().len() {
                assert!(
                    complete[k] + fit <= rings[k][1] + 1e-3,
                    "width {width}, level {k} outer"
                );
                if k + 1 < fine_levels().len() && rings[k][0] > 0.0 {
                    let inner = complete[k + 1] * (1.0 - width) - fit;
                    assert!(
                        inner >= rings[k][0] - 1e-3,
                        "width {width}, level {k} inner"
                    );
                }
            }
        }
    }

    /// A chain of landings, each set laid to cover the one it replaces, keeps
    /// its fit and its rings steady (`distance-lod-fade`, "A runaway fit"):
    /// the fit never exceeds a level's own margin, so the cover cannot feed
    /// the next set's widening, and the finest level's records stay inside
    /// the band, the margin and the one move.
    #[test]
    fn a_chain_of_landings_does_not_widen_the_records() {
        let width = 0.3;
        let mut anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let first: Vec<Band> = (0..fine_levels().len())
            .map(|k| lay_band(k, anchor, &band_m(), REGEN_DISTANCE_M, None, width))
            .collect();
        let mut old = Replaced {
            anchor,
            complete: std::array::from_fn(|k| first[k].complete_m),
            width,
            fit_m: 0.0,
        };
        old.fit_m = fit_of(
            &old.complete,
            &std::array::from_fn(|k| first[k].ring),
            width,
            REGEN_DISTANCE_M,
        );
        let margin = REGEN_DISTANCE_M + 3.0 * tile_width_m(11);
        let mut finest_outer = Vec::new();
        for _ in 0..6 {
            // A step of the walk's margin, the way a set is requested.
            let axis = anchor.any_orthonormal_vector();
            anchor = Quat::from_axis_angle(axis, REGEN_DISTANCE_M / planet_radius()) * anchor;
            let bands: Vec<Band> = (0..fine_levels().len())
                .map(|k| {
                    lay_band(
                        k,
                        anchor,
                        &band_m(),
                        REGEN_DISTANCE_M,
                        cover_ring(k, anchor, &old, REGEN_DISTANCE_M),
                        width,
                    )
                })
                .collect();
            let complete: [f32; 4] = std::array::from_fn(|k| bands[k].complete_m);
            let rings: [[f32; 2]; 4] = std::array::from_fn(|k| bands[k].ring);
            let fit = fit_of(&complete, &rings, width, REGEN_DISTANCE_M);
            assert!(
                fit <= margin + 1e-3,
                "the fit {fit} m past the finest margin {margin}"
            );
            finest_outer.push(rings[3][1]);
            old = Replaced {
                anchor,
                complete,
                width,
                fit_m: fit,
            };
        }
        let spread = finest_outer.iter().cloned().fold(0.0f32, f32::max)
            - finest_outer.iter().cloned().fold(f32::INFINITY, f32::min);
        assert!(
            spread < 1.0,
            "the finest records grew landing by landing: {finest_outer:?}"
        );
        assert!(
            finest_outer[0] <= band_m()[3] + 2.0 * margin + REGEN_DISTANCE_M + 1.0,
            "the finest records reach {} m",
            finest_outer[0]
        );
    }

    /// A set that finishes building inside the last landing's dissolve waits
    /// for exactly the rest of it, and one that finishes after it does not
    /// wait (`two-set-dissolve`): the GPU keeps two sets, and a third landing
    /// would cut the dissolve short.
    #[test]
    fn a_set_landing_inside_a_dissolve_waits_for_it_to_end() {
        let fade = 1.0;
        assert_eq!(
            hold_for(None, 5.0, fade),
            0.0,
            "no landing yet: none to wait for"
        );
        assert!((hold_for(Some(10.0), 10.25, fade) - 0.75).abs() < 1e-6);
        assert_eq!(
            hold_for(Some(10.0), 11.0, fade),
            0.0,
            "the dissolve has ended"
        );
        assert_eq!(hold_for(Some(10.0), 12.5, fade), 0.0);
        assert_eq!(hold_for(Some(10.0), 10.1, 0.0), 0.0, "no dissolve: no hold");
        // The render world's dissolve has ended on exactly the frame the hold
        // releases: it is running while `now - landed < fade`, the hold while
        // `fade - (now - landed) > 0`, the same comparison on the same clock.
        for now in [10.999_f32, 11.0, 11.001] {
            let running = now - 10.0 < fade;
            assert_eq!(hold_for(Some(10.0), now, fade) > 0.0, running);
        }
    }

    #[test]
    fn the_level_underfoot_is_the_finest_complete_band_that_reaches_it() {
        let anchor = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let set = super::near_field_tests::set_with_bands(anchor, band_m());
        assert_eq!(set.level_at(anchor), Some(11));
        assert_eq!(set.level_at(metres_away(anchor, 100.0)), Some(11));
        assert_eq!(set.level_at(metres_away(anchor, 400.0)), Some(10));
        assert_eq!(set.level_at(metres_away(anchor, 1_000.0)), Some(9));
        assert_eq!(set.level_at(metres_away(anchor, 2_000.0)), Some(8));
        assert_eq!(set.level_at(metres_away(anchor, 3_000.0)), None);
        let away = set.metres_from_anchor(metres_away(anchor, 250.0));
        assert!((away - 250.0).abs() < 0.5, "measured {away} m for 250 m");
    }

    #[test]
    fn a_truncated_band_stops_answering_where_it_stops_being_complete() {
        let anchor = Vec3::Y;
        let set = set_with_bands(anchor, [2_400.0, 1_200.0, 600.0, 120.0]);
        assert_eq!(set.level_at(metres_away(anchor, 200.0)), Some(10));
    }

    #[test]
    fn the_readout_line_names_a_missing_column_loudly() {
        let near = NearField {
            level: Some(11),
            column: false,
            from_anchor_m: 97.0,
            rebuild_s: Some(2.5),
            columns: 3_105,
        };
        let line = near.line();
        assert!(line.contains("L11") && line.contains("NO COLUMN"), "{line}");
        assert!(
            line.contains("97 m") && line.contains("rebuilding 2.5 s"),
            "{line}"
        );
        assert_eq!(
            NearField::default().line(),
            "underfoot L7 base, NO COLUMN | 0 m from anchor | 0 columns"
        );
    }
}

#[cfg(test)]
mod streaming_cost {
    //! A measurement instrument for the near-field-streaming and
    //! fine-set-in-a-second changes: what a fine-set rebuild costs, split into
    //! the bands laid, the records and the tier, on one thread and on every
    //! core, and what one column and the worm gather cost on their own.
    //! Ignored because it takes seconds; run it with
    //! `cargo test -p pbd-app --release --lib streaming_cost -- --ignored --nocapture`.
    use super::*;
    use crate::planet::terrain::terrain_config;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn what_the_near_field_costs_to_build() {
        let anchor = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let settings = ColumnSettings::default();
        let edits = Edits::default();
        for (k, level) in fine_levels().iter().enumerate() {
            let started = Instant::now();
            let band = lay_band(k, anchor, &band_m(), REGEN_DISTANCE_M, None, 0.0);
            eprintln!(
                "level {level}: {} cells laid in {:.0} ms",
                band.cells.len(),
                started.elapsed().as_secs_f64() * 1000.
            );
        }
        let field = settings.worms();
        let started = Instant::now();
        let region = pbd_core::worms::gather(&field, terrain_config(), anchor, settings.reach_m);
        let gathered = started.elapsed().as_secs_f64() * 1000.;
        let whole = |threads: usize| {
            let started = Instant::now();
            let set = generate_fine_on(anchor, &settings, &edits, threads);
            (set, started.elapsed().as_secs_f64() * 1000.)
        };
        let (serial, one) = whole(1);
        let threads = build_threads();
        let (_, all) = whole(threads);
        let mut finest = serial.levels[3].to_vec();
        let started = Instant::now();
        let tier = column::build(
            anchor,
            &mut finest,
            &serial.finest_neighbors,
            &settings,
            &edits,
        );
        let built = started.elapsed().as_secs_f64() * 1000.;
        eprintln!(
            "tier: {} columns, worm gather {gathered:.1} ms, build (gather + columns + reconcile + \
             relight) {built:.1} ms",
            tier.columns.len(),
        );
        let started = Instant::now();
        for cell in finest.iter().take(500) {
            let direction = Vec3::from_slice(&cell.direction_height[..3]);
            std::hint::black_box(pbd_core::column::generate_edited(
                &region,
                &field,
                terrain_config(),
                direction,
                edits.for_cell(cell.key()),
            ));
        }
        eprintln!(
            "one column, generated alone: {:.3} ms (over 500)",
            started.elapsed().as_secs_f64() * 1000. / 500.
        );
        eprintln!(
            "generate_fine whole ({} records, tier {}): one thread {one:.0} ms, {threads} threads \
             {all:.0} ms",
            serial.levels.iter().map(|l| l.len()).sum::<usize>(),
            serial.columns.columns.len()
        );
    }
}

#[cfg(test)]
mod fast_build_tests {
    use super::*;

    /// The parallel build is the serial build, record for record and byte
    /// for byte: a thread count is never allowed to change the world.
    #[test]
    fn the_parallel_build_is_the_serial_build() {
        let anchor = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let settings = ColumnSettings::default();
        let serial = generate_fine_on(anchor, &settings, &Edits::new(), 1);
        let parallel = generate_fine_on(anchor, &settings, &Edits::new(), 6);
        assert_eq!(serial.complete, parallel.complete);
        assert_eq!(serial.finest_radius, parallel.finest_radius);
        assert_eq!(serial.finest_neighbors, parallel.finest_neighbors);
        for ((one, many), level) in serial
            .levels
            .iter()
            .zip(&parallel.levels)
            .zip(fine_levels())
        {
            assert_eq!(one.len(), many.len());
            assert!(
                bytemuck::cast_slice::<GpuCell, u8>(one)
                    == bytemuck::cast_slice::<GpuCell, u8>(many),
                "level {level} differs between one thread and six"
            );
        }
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(serial.columns.gpu_records()),
            bytemuck::cast_slice::<_, u8>(parallel.columns.gpu_records())
        );
    }

    /// A cell laid by two sets round different anchors is the same floats in
    /// both: its direction, its owners and its corners. A landing's dissolve
    /// lets a fine cell both partitions draw alike be drawn once, from the new
    /// set, and its twin in the old set stand aside, each deciding from its own
    /// record (`two-set-dissolve`); the decisions agree only if the records do.
    #[test]
    fn a_cell_is_the_same_floats_in_every_set_that_lays_it() {
        let a = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let b = Quat::from_axis_angle(a.any_orthonormal_vector(), 230.0 / planet_radius()) * a;
        let settings = ColumnSettings::default();
        let one = generate_fine_on(a, &settings, &Edits::new(), 4);
        let two = generate_fine_on(b, &settings, &Edits::new(), 4);
        let bits = |v: &[f32]| v[..3].iter().map(|f| f.to_bits()).collect::<Vec<_>>();
        let mut shared = 0usize;
        for (k, level) in fine_levels().iter().enumerate() {
            let by_key: HashMap<u32, &GpuCell> = one.levels[k]
                .iter()
                .map(|cell| (cell.key(), cell))
                .collect();
            for cell in two.levels[k].iter() {
                let Some(twin) = by_key.get(&cell.key()) else {
                    continue;
                };
                shared += 1;
                assert_eq!(
                    cell.metadata[0], twin.metadata[0],
                    "level {level}: degree or level"
                );
                assert_eq!(bits(&cell.direction_height), bits(&twin.direction_height));
                assert_eq!(bits(&cell.owner_a), bits(&twin.owner_a));
                assert_eq!(bits(&cell.owner_b), bits(&twin.owner_b));
                // The same corners; the ring may start at another corner.
                let ring = |c: &GpuCell| {
                    let mut corners: Vec<Vec<u32>> =
                        c.corners[..c.degree()].iter().map(|c| bits(c)).collect();
                    corners.sort_unstable();
                    corners
                };
                assert_eq!(ring(cell), ring(twin), "level {level}: the corners differ");
            }
        }
        assert!(shared > 100_000, "the sets share only {shared} cells");
    }

    fn floor_of(cell: &GpuCell, side: usize) -> f32 {
        match side {
            0 => cell.owner_a[3],
            1 => cell.owner_b[3],
            _ => cell.floors[side - 2],
        }
    }

    /// Every side the SHADER reads a floor on carries the full floor.
    ///
    /// This is `planet_surface.wgsl`'s wall branch in Rust: a level coarser
    /// than the finest, the neighbour found by reflecting the centre through
    /// the edge's midpoint, and `covered_by_finer` against the set's own
    /// partition. Wherever that holds, the record's floor must be what
    /// `fine_floor` gives for the edge, computed afresh. It also reports how
    /// many sides that is, which is the size of the ring the build still pays
    /// seventeen samples for.
    #[test]
    fn a_floor_is_computed_wherever_the_shader_reads_one() {
        let anchor = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let set = generate_fine(anchor, &ColumnSettings::default(), &Edits::new());
        let params = LodParams::of(&set);
        let bands = params.bands.to_array();
        let mut read = 0usize;
        let mut sides = 0usize;
        for k in 0..fine_levels().len() - 1 {
            let laid = lay_band(k, anchor, &band_m(), REGEN_DISTANCE_M, None, 0.0);
            assert_eq!(laid.cells.len(), set.levels[k].len());
            for (local, cell) in laid.cells.iter().zip(set.levels[k].iter()) {
                let axis = Vec3::from_slice(&cell.direction_height[..3]);
                let degree = cell.degree();
                for side in 0..degree {
                    sides += 1;
                    let a = Vec3::from_slice(&cell.corners[side][..3]);
                    let b = Vec3::from_slice(&cell.corners[(side + 1) % degree][..3]);
                    let mid = (a + b).normalize();
                    let neighbor = (2.0 * mid - axis).normalize();
                    if neighbor.dot(params.player) <= bands[k + 1] {
                        continue;
                    }
                    read += 1;
                    let expected = fine_floor(
                        local.cell.direction,
                        local.neighbor_directions[side],
                        &mut Heights::default(),
                    );
                    assert_eq!(
                        floor_of(cell, side),
                        expected,
                        "level {} side {side}: the shader reads a floor the build skipped",
                        fine_levels()[k]
                    );
                }
            }
        }
        assert!(read > 1_000, "only {read} floored sides were checked");
        println!(
            "{read} of {sides} coarse sides are read as floors ({:.1}%)",
            100.0 * read as f32 / sides as f32
        );
    }
}

#[cfg(test)]
mod seam_report {
    use super::*;
    use crate::planet::terrain::{planet_radius, terrain_config};

    /// How far a coarse cell's wall can stop ABOVE the finer caps it meets.
    ///
    /// A wall runs from this cell's cap down to the neighbour's, and where the
    /// neighbour's region is drawn by a finer band it goes to the fine FLOOR
    /// instead: one sample, the height at the shared edge's midpoint. The cells
    /// actually drawn along that edge are many, and any of them lower than that
    /// one sample is a cell whose cap the wall does not reach - which is a slit
    /// of sky between the wall's foot and the ground.
    ///
    /// This measures the shortfall off the real height field rather than a
    /// picture: for a coarse edge, the midpoint sample against the lowest of
    /// the samples along the edge itself.
    /// Not only a report: no edge may be short by a whole cell, which is the
    /// state this found before `fine_floor` took the lowest cap rather than
    /// the midpoint (0.45 m on average, 2.0 m at worst, one edge in eighty
    /// short by more than a cell). A slit a cell tall is sky through the
    /// ground, and it is the thing this measurement exists to keep shut.
    #[test]
    fn a_wall_reaches_within_a_cell_of_the_lowest_ground_it_meets() {
        let anchor = Vec3::new(0.8772014, 0.48012277, 0.0).normalize();
        let mut heights = Heights::default();
        let golden = std::f32::consts::PI * (3.0 - 5_f32.sqrt());
        let mut worst: f32 = 0.0;
        let mut over_a_metre = 0usize;
        let mut edges = 0usize;
        let mut total: f64 = 0.0;
        // Edges of about a coarse cell's width, spread over the region the
        // player can see: a level-10 cell is twice a level-11 cell across.
        let span = 2.0 * 1.2087 / (1u32 << 10) as f32;
        for i in 0..4_000 {
            let t = golden * i as f32;
            let r = 0.02 * (i as f32 / 4_000.0).sqrt();
            let (a, b) = anchor.any_orthonormal_pair();
            let here = (anchor + a * (r * t.cos()) + b * (r * t.sin())).normalize();
            let there = (here + a * span).normalize();
            if heights.at(here) < terrain_config().sea_level_m
                || heights.at(there) < terrain_config().sea_level_m
            {
                continue;
            }
            edges += 1;
            // What the RECORD carries as this edge's floor, against the lowest
            // cap actually on it. Sampled finer than `fine_floor` does, so the
            // check cannot pass by measuring itself.
            let carried = fine_floor(here, there, &mut heights);
            let mut lowest = carried;
            for k in 1..64 {
                let f = k as f32 / 64.0;
                lowest = lowest.min(heights.at((here * (1.0 - f) + there * f).normalize()));
            }
            let short = carried - lowest;
            total += short as f64;
            worst = worst.max(short);
            over_a_metre += (short > 1.0) as usize;
        }
        assert!(
            over_a_metre == 0,
            "{over_a_metre} of {edges} edges leave a slit a whole cell tall"
        );
        println!(
            "\ncoarse walls, {edges} land edges of {:.1} m: the recorded floor stands above the \
             lowest cap it meets by {:.2} m on average, {:.1} m at worst; {} edges ({:.1}%) \
             are short by more than a metre, which is a slit a cell tall",
            span * planet_radius(),
            total / edges.max(1) as f64,
            worst,
            over_a_metre,
            100.0 * over_a_metre as f32 / edges.max(1) as f32
        );
    }
}

#[cfg(test)]
mod key_tests {
    //! `exact-cell-keys`: every record carries its cell's exact key beside
    //! the old hash, which stays the shaders' seed.
    use super::*;
    use crate::planet::NO_KEY;
    use pbd_core::topology::icosahedron;
    use std::collections::HashMap;

    /// Every fine record of a set built at the spawn carries the key of the
    /// lattice point at its own centre, and, as its seed, the hash that point
    /// was given before keys (task 3.1). The keys of a level are all
    /// different, and the base is not asked.
    #[test]
    fn every_record_carries_its_own_key_and_its_old_seed() {
        let spawn = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let set = generate_fine(spawn, &ColumnSettings::default(), &Edits::new());
        let mut lattice = Lattice::default();
        for (k, records) in set.levels.iter().enumerate() {
            assert!(!records.is_empty(), "level {} laid", fine_levels()[k]);
            let mut keys = Vec::with_capacity(records.len());
            for record in records.iter() {
                let key = record.key();
                assert_ne!(key, NO_KEY);
                let address = cell_key::unpack(key).expect("a key unpacks");
                assert_eq!(address.level, fine_levels()[k]);
                let at = lattice.position(LatticePointOf(address).into());
                assert_eq!(
                    at.to_array(),
                    record.direction_height[..3],
                    "the key names the cell's own point"
                );
                assert!(
                    cell_key::addresses(address)
                        .into_iter()
                        .any(|a| cell_key::old_hash(a) == record.metadata[3]),
                    "the seed is the point's old hash"
                );
                keys.push(key);
            }
            let laid = keys.len();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), laid, "level {} keys unique", fine_levels()[k]);
        }
    }

    /// The same cell gets the same key from anchors on two different faces
    /// (task 2.2): the finest bands laid either side of the edge between
    /// faces 0 and 4 share cells on and around the seam, and every shared
    /// cell has one key in both.
    #[test]
    fn a_seam_cell_gets_one_key_from_either_side() {
        let (vertices, faces) = icosahedron();
        let [a, b, c] = faces[0];
        let [d, e, f] = faces[4];
        // The edge the two faces share, and a step toward each face's middle.
        let shared: Vec<usize> = [a, b, c]
            .into_iter()
            .filter(|v| [d, e, f].contains(v))
            .collect();
        assert_eq!(shared.len(), 2);
        let seam = (vertices[shared[0]] + vertices[shared[1]]).normalize();
        let middle = |face: [usize; 3]| {
            (vertices[face[0]] + vertices[face[1]] + vertices[face[2]]).normalize()
        };
        let toward = |target: Vec3, metres: f32| {
            let axis = seam.cross(target).normalize();
            Quat::from_axis_angle(axis, metres / planet_radius()) * seam
        };
        let lay = |anchor: Vec3| {
            let band = lay_band(3, anchor, &band_m(), REGEN_DISTANCE_M, None, 0.0);
            band.cells
                .iter()
                .map(|local| (local.cell.direction.to_array().map(f32::to_bits), local))
                .map(|(at, local)| (at, (exact_key(local), local.point)))
                .collect::<HashMap<_, _>>()
        };
        let one = lay(toward(middle(faces[0]), 80.0));
        let other = lay(toward(middle(faces[4]), 80.0));
        let (mut shared_cells, mut on_the_seam, mut met_differently) = (0, 0, 0);
        for (at, (key, point)) in &one {
            let Some((other_key, other_point)) = other.get(at) else {
                continue;
            };
            shared_cells += 1;
            assert_eq!(key, other_key, "one key for the cell at {at:?}");
            if cell_key::addresses((*point).into()).len() > 1 {
                on_the_seam += 1;
            }
            if point != other_point {
                met_differently += 1;
            }
        }
        eprintln!(
            "{shared_cells} cells in both bands, {on_the_seam} on the seam, {met_differently} met by different addresses"
        );
        assert!(shared_cells > 1_000, "the bands overlap");
        assert!(on_the_seam > 100, "the overlap straddles the seam");
    }

    /// A `cell_key::Address` as the lattice's own point type.
    struct LatticePointOf(cell_key::Address);

    impl From<LatticePointOf> for super::super::lattice::LatticePoint {
        fn from(LatticePointOf(a): LatticePointOf) -> Self {
            Self {
                face: a.face,
                level: a.level,
                i: a.i,
                j: a.j,
            }
        }
    }
}

/// `tool-crafting` task 1.4: the ground a new world starts on has what the
/// hands need within 200 m of the default spawn - trees (the foliage pass's
/// own rule, `pbd_core::flora::grows_tree`, on the ids and words the records
/// carry), grass for fibre and earth for loose stone - so the route the core
/// tests (`gather::a_new_world_reaches_a_stone_pick_by_hand`) can be walked.
#[cfg(test)]
mod tool_crafting_ground {
    use super::*;

    #[test]
    fn the_spawn_has_trees_grass_and_earth_within_200_m() {
        let spawn = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        assert!(surface_height(spawn) > 0.0, "the spawn is dry land");
        let cells =
            Lattice::default().cells_in_band(finest_level(), spawn, 0.0, 200.0 / planet_radius());
        assert!(cells.len() > 1000, "{} cells", cells.len());
        let (mut trees, mut grass, mut land) = (0, 0, 0);
        for local in &cells {
            let height = surface_height(local.cell.direction);
            if height <= 0.0 {
                continue;
            }
            land += 1;
            let word = surface_code(local.cell.direction, height);
            if matches!(word & 0xff, 2 | 3 | 7) {
                grass += 1;
            }
            if pbd_core::flora::grows_tree(
                &crate::planet::terrain_config().trees,
                tree_id(local),
                word,
            ) {
                trees += 1;
            }
        }
        // Three branches make a workbench and a pick; the earth under any
        // dry cell gives loose stone, the grass fibre.
        assert!(trees >= 3, "{trees} trees within 200 m");
        assert!(grass >= 30, "{grass} grass cells");
        assert!(land >= 100, "{land} dry cells");
        eprintln!("within 200 m of the spawn: {trees} trees, {grass} grass cells, {land} dry");
    }
}

/// A set landing with what was edited while it built (`edit-pipeline` 1b).
#[cfg(test)]
mod landing_replay {
    use super::*;

    /// `edit-pipeline` 5: applying a sequence of edits in order gives the
    /// same tier whether each is applied and relit on its own or all are
    /// applied and relit once, and the same columns as a tier built from cold
    /// with them: the property a shared world rests on, and the one a replay
    /// after a server's order needs.
    #[test]
    fn a_sequence_of_edits_applied_in_order_is_the_tier_built_with_them() {
        use pbd_core::edits::Edit;
        use pbd_core::terrain::Material;
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let settings = ColumnSettings::default();
        let set = generate_fine(anchor, &settings, &Edits::new());
        let dry: Vec<usize> = (0..set.levels[3].len())
            .filter(|&record| {
                let slot = set.columns.slots[record];
                // Dry, and no river's bank or levee within 12 m: a dig there
                // lets its water out, which a tier built from cold settles
                // and an applied edit leaves to the liquid rule's ticks.
                slot != usize::MAX
                    && set.columns.gpu_records()[slot].more[3] & column::RIM_BIT == 0
                    && pbd_core::rivers::beside(
                        crate::planet::terrain::terrain_config(),
                        Vec3::from_slice(&set.levels[3][record].direction_height[..3])
                            .normalize_or(Vec3::Y),
                        12.0,
                    )
                    .is_none()
                    && set.columns.column(record).is_some_and(|c| {
                        c.surface().is_some_and(|top| {
                            c.material(top + 1) == Material::Air
                                && (0..pbd_core::column::LAYERS).all(|l| !c.material(l).is_water())
                        })
                    })
            })
            .step_by(131)
            .take(8)
            .collect();
        assert!(dry.len() >= 6, "{}", dry.len());
        // Digs, places on top, a lamp, and one cell dug twice and refilled.
        let mut sequence = Vec::new();
        for (n, &record) in dry.iter().enumerate() {
            let cell = set.levels[3][record].key();
            let top = set.columns.column(record).unwrap().surface().unwrap();
            let edit = |layer: usize, material| Edit {
                cell,
                layer: layer as u16,
                material,
            };
            match n % 3 {
                0 => sequence.extend([edit(top, Material::Air), edit(top - 1, Material::Air)]),
                1 => sequence.extend([
                    edit(top + 1, Material::Stone),
                    edit(top + 2, Material::Torch),
                ]),
                _ => sequence.extend([
                    edit(top, Material::Air),
                    edit(top, Material::Dirt),
                    edit(top - 1, Material::Air),
                ]),
            }
        }
        let mut all = Edits::new();
        for &edit in &sequence {
            all.set(edit);
        }
        // One at a time, as clicks come.
        let mut stepwise = set.clone();
        let mut so_far = Edits::new();
        for &edit in &sequence {
            so_far.set(edit);
            assert_eq!(stepwise.apply(edit, &so_far), Applied::Written, "{edit:?}");
            stepwise.finish_edits();
        }
        // All of them, relit once, as a server's batch comes.
        let mut batch = set.clone();
        for &edit in &sequence {
            batch.apply(edit, &all);
        }
        batch.finish_edits();
        let bytes = |s: &FineSet| bytemuck::cast_slice::<_, u8>(s.columns.gpu_records()).to_vec();
        assert!(bytes(&stepwise) == bytes(&batch), "the records agree");
        // And from cold: a tier generated with the edits.
        let cold = generate_fine(anchor, &settings, &all);
        for record in 0..set.levels[3].len() {
            let (Some(a), Some(b)) = (stepwise.columns.column(record), cold.columns.column(record))
            else {
                continue;
            };
            let slot = stepwise.columns.slots[record];
            for layer in 0..pbd_core::column::LAYERS {
                assert_eq!(
                    a.material(layer),
                    b.material(layer),
                    "record {record} layer {layer}"
                );
                assert_eq!(
                    stepwise.columns.light_at(slot, layer),
                    batch.columns.light_at(slot, layer),
                    "record {record} layer {layer} light"
                );
            }
        }
        for &record in &dry {
            let key = set.levels[3][record].key();
            assert!(stepwise.missing_edits(&all).iter().all(|m| m.0 != key));
        }
    }

    /// `edit-pipeline` 1b, the owner's vanished lamp (2026-11-16: "I placed a
    /// lamp but it somehow despawned"). A set is built from the edits as they
    /// stood at its request; every light and a dig are accepted while it
    /// builds. Landed as built, none of them is in it, which is what the
    /// player saw. Replayed at its landing, it is the tier a build from the
    /// edits after would make: every column, every record and every cell's
    /// light. A cell past the tier's edge is adopted with its lamp, as an
    /// edit there is.
    #[test]
    fn a_set_built_before_lamps_and_a_dig_lands_with_them() {
        use pbd_core::edits::Edit;
        use pbd_core::terrain::Material;
        let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let settings = ColumnSettings::default();
        let before = Edits::new();
        let mut set = generate_fine(anchor, &settings, &before);
        // Interior columns well apart, so each light has a column of its own
        // (one lamp to a column) and none is the rim.
        let interior: Vec<usize> = (0..set.levels[3].len())
            .filter(|&record| {
                let slot = set.columns.slots[record];
                slot != usize::MAX
                    && set.columns.gpu_records()[slot].more[3] & column::RIM_BIT == 0
                    // Dry ground with open air over it: no river or sea to
                    // stand a lamp in.
                    && set.columns.column(record).is_some_and(|c| {
                        c.surface().is_some_and(|top| {
                            c.material(top + 1) == Material::Air
                                && (0..pbd_core::column::LAYERS).all(|l| !c.material(l).is_water())
                        })
                    })
            })
            .step_by(97)
            .collect();
        assert!(
            interior.len() > Material::LAMPS.len() + 2,
            "{}",
            interior.len()
        );
        let top =
            |set: &FineSet, record: usize| set.columns.column(record).unwrap().surface().unwrap();
        let mut now = before.clone();
        let mut lit = Vec::new();
        for (&lamp, &record) in Material::LAMPS.iter().zip(&interior) {
            let layer = top(&set, record) + 1;
            now.set(Edit {
                cell: set.levels[3][record].key(),
                layer: layer as u16,
                material: lamp,
            });
            lit.push((record, layer, lamp));
        }
        let dug = interior[Material::LAMPS.len()];
        let dug_layer = top(&set, dug);
        now.set(Edit {
            cell: set.levels[3][dug].key(),
            layer: dug_layer as u16,
            material: Material::Air,
        });
        // A block placed on the ground and a torch stood on it: the block
        // raises the cell's cap and puts out any tree there, as the edit did
        // live, so a rebuild must not grow the tree back through the torch.
        let raised = interior[Material::LAMPS.len() + 1];
        let block_layer = top(&set, raised) + 1;
        for (layer, material) in [
            (block_layer, Material::Stone),
            (block_layer + 1, Material::Torch),
        ] {
            now.set(Edit {
                cell: set.levels[3][raised].key(),
                layer: layer as u16,
                material,
            });
        }
        // And one past the edge: a finest record with no column.
        let outside = (0..set.levels[3].len())
            .find(|&record| set.columns.slots[record] == usize::MAX)
            .expect("a finest record past the tier");
        let outside_layer = set
            .adoptable(outside, &before)
            .and_then(|c| c.surface())
            .expect("ground")
            + 1;
        now.set(Edit {
            cell: set.levels[3][outside].key(),
            layer: outside_layer as u16,
            material: Material::Torch,
        });

        // The bug: the set as built has none of it.
        for &(record, layer, lamp) in &lit {
            assert_eq!(
                set.columns.column(record).unwrap().material(layer),
                Material::Air,
                "{lamp:?} is not in a set built before it"
            );
        }

        // And the landing's check names every one of them (the cell past the
        // edge has no column, and is drawn from the heightfield).
        let missing = set.missing_edits(&now);
        assert_eq!(missing.len(), lit.len() + 3, "{missing:?}");
        assert_eq!(report_missing_edits(&set, &now, "a test"), lit.len() + 3);

        let replayed = set.replay(&before, &now);
        assert!(
            set.missing_edits(&now).is_empty(),
            "nothing lost after the replay"
        );
        assert_eq!(replayed, lit.len() + 3, "every cell edited since");
        assert_eq!(set.replay(&now, &now), 0, "nothing to replay twice");

        for &(record, layer, lamp) in &lit {
            let slot = set.columns.slots[record];
            assert_eq!(set.columns.column(record).unwrap().material(layer), lamp);
            assert_eq!(
                (set.columns.gpu_records()[slot].more[3] >> column::TORCH_SHIFT)
                    & column::LAMP_LAYER_MASK,
                layer as u32 + 1,
                "{lamp:?}: its record draws it"
            );
            // An electric lamp is dark until its line lights it.
            if !lamp.dusk_lit() && lamp != Material::ElectricLamp {
                assert_eq!(
                    set.columns.light_at(slot, layer).block(),
                    lamp.emission(),
                    "{lamp:?} lights its cell"
                );
            }
        }
        assert_eq!(
            set.columns.column(dug).unwrap().material(dug_layer),
            Material::Air,
            "the hole stays dug"
        );
        let cap = set.levels[3][raised];
        assert_eq!(
            cap.direction_height[3],
            pbd_core::column::layer_altitude(block_layer) + 1.0,
            "the block raised the cap"
        );
        assert_eq!(
            cap.metadata[1] & 0xff,
            super::super::terrain::render_code(Material::Stone),
            "and the cap wears it, so no tree stands there"
        );
        let adopted = set.columns.column(outside).expect("adopted");
        assert_eq!(adopted.material(outside_layer), Material::Torch);

        // Exactly the tier a build from the edits after makes, everywhere it
        // has a column (the adopted one is past that build's edge).
        let fresh = generate_fine(anchor, &settings, &now);
        for record in 0..fresh.levels[3].len() {
            let slot = fresh.columns.slots[record];
            if slot == usize::MAX {
                continue;
            }
            assert_eq!(set.columns.slots[record], slot, "record {record}");
            let (a, b) = (
                set.columns.column(record).unwrap(),
                fresh.columns.column(record).unwrap(),
            );
            for layer in 0..pbd_core::column::LAYERS {
                assert_eq!(
                    a.material(layer),
                    b.material(layer),
                    "record {record} layer {layer}"
                );
                assert_eq!(
                    set.columns.light_at(slot, layer),
                    fresh.columns.light_at(slot, layer),
                    "record {record} layer {layer}: light"
                );
            }
            assert_eq!(
                bytemuck::bytes_of(&set.columns.gpu_records()[slot]),
                bytemuck::bytes_of(&fresh.columns.gpu_records()[slot]),
                "record {record}: its GPU record"
            );
            assert_eq!(
                bytemuck::bytes_of(&set.levels[3][record]),
                bytemuck::bytes_of(&fresh.levels[3][record]),
                "record {record}: its cell record"
            );
        }
    }
}

/// `flora-v2` 12.11: the owner's sea shore (`18.86 27.54`, "is that tree in
/// your screenshot in the river?"). No record under the high-water line, on
/// the column tier or beyond it, stands a tree; the same words without the
/// bit, which is what the records were before, stood beach trees in the
/// sea.
#[cfg(test)]
mod flooded_ground {
    use super::*;

    #[test]
    fn no_tree_stands_where_the_sea_covers_the_cell() {
        let d = pbd_core::geo::direction(pbd_core::geo::LatLon {
            lat: 18.86_f32.to_radians(),
            lon: 27.54_f32.to_radians(),
        });
        let cfg = crate::planet::terrain_config();
        let line = crate::planet::terrain::high_water_m();
        let flooded = 1 << crate::planet::terrain::FLOODED_BIT;
        let cells =
            Lattice::default().cells_in_band(finest_level(), d, 0.0, 80.0 / planet_radius());
        let (mut under, mut stood_before) = (0, 0);
        for local in &cells {
            let height = surface_height(local.cell.direction);
            let far = surface_code(local.cell.direction, height);
            // On the tier: the record reconciled from the generated column.
            let column = pbd_core::column::generate_solid(cfg, local.cell.direction);
            let mut finest = vec![<crate::planet::GpuCell as bytemuck::Zeroable>::zeroed()];
            finest[0].metadata[1] = far;
            crate::planet::column::reconcile_surface(&mut finest, &[], 0, &column);
            let near = finest[0].metadata[1];
            let top = column
                .surface()
                .map(|t| pbd_core::column::layer_altitude(t) + 1.0);
            let id = tree_id(local);
            for (word, top_m) in [(far, Some(height)), (near, top)] {
                let wet = top_m.is_some_and(|t| t < line);
                assert_eq!(
                    word & flooded != 0,
                    wet,
                    "the bit at {top_m:?} against {line}"
                );
                if wet {
                    under += 1;
                    assert!(
                        !pbd_core::flora::grows_tree(&cfg.trees, id, word),
                        "a tree under the high water at {top_m:?}"
                    );
                    stood_before +=
                        usize::from(pbd_core::flora::grows_tree(&cfg.trees, id, word & !flooded));
                }
            }
        }
        assert!(under > 100, "{under} records under the line");
        assert!(
            stood_before > 0,
            "the spot stood no tree in the water before"
        );
    }

    /// `flora-v2` 12.13: on the newest generator the finest cells round
    /// warm beaches stand acacias behind them, on their far records and on
    /// the column tier's alike, and no tree stands on a cell under the high
    /// water: no acacia, nor any other.
    #[test]
    fn beach_acacias_stand_behind_the_beach_on_the_newest_version() {
        use pbd_core::flora::{BEACH_BACK_BIT, grows_tree, tree_biome};
        let cfg = crate::planet::terrain_config();
        assert!(
            cfg.beach_back.is_some(),
            "the newest version has a beach back"
        );
        let flooded = 1 << crate::planet::terrain::FLOODED_BIT;
        let (mut spots, mut backs, mut acacias, mut under) = (0, 0, 0, 0);
        for lat in (-30..=30).step_by(4).map(|d| d as f32) {
            for lon in (-180..180).step_by(3).map(|d| d as f32) {
                let d = pbd_core::geo::direction(pbd_core::geo::LatLon {
                    lat: lat.to_radians(),
                    lon: lon.to_radians(),
                });
                let word = surface_code(d, surface_height(d));
                if (word >> 8) & 0xff != 1 {
                    continue;
                }
                spots += 1;
                let cells = Lattice::default().cells_in_band(
                    finest_level(),
                    d,
                    0.0,
                    30.0 / planet_radius(),
                );
                for local in &cells {
                    let dir = local.cell.direction;
                    let far = surface_code(dir, surface_height(dir));
                    let column = pbd_core::column::generate_solid(cfg, dir);
                    let mut finest = vec![<crate::planet::GpuCell as bytemuck::Zeroable>::zeroed()];
                    finest[0].metadata[1] = far;
                    crate::planet::column::reconcile_surface(&mut finest, &[], 0, &column);
                    let near = finest[0].metadata[1];
                    assert_eq!(
                        (near >> BEACH_BACK_BIT) & 1,
                        (far >> BEACH_BACK_BIT) & 1,
                        "the tier keeps the bit"
                    );
                    let id = tree_id(local);
                    for word in [far, near] {
                        if word & flooded != 0 {
                            under += 1;
                            assert!(!grows_tree(&cfg.trees, id, word), "a tree in the sea");
                        }
                    }
                    if (far >> BEACH_BACK_BIT) & 1 == 0 {
                        continue;
                    }
                    backs += 1;
                    assert_eq!(far & flooded, 0, "a back under the high water");
                    if grows_tree(&cfg.trees, id, far) && grows_tree(&cfg.trees, id, near) {
                        let p = pbd_core::tree_kit::pick(id, tree_biome(far)).unwrap();
                        assert_eq!(p.species, pbd_core::tree_kit::Species::Acacia);
                        acacias += 1;
                    }
                }
            }
        }
        eprintln!(
            "BEACH_ACACIA {spots} warm beach spots, {backs} back cells, {acacias} acacias, \
             {under} records under the high water"
        );
        assert!(spots > 20 && under > 100, "{spots} spots, {under} under");
        assert!(backs > 200, "{backs} back cells");
        // The beach's rate, 15 in 256 (6%), on the back's grass and sand.
        let share = acacias as f32 / backs as f32;
        assert!(
            (0.02..0.10).contains(&share),
            "{acacias} acacias on {backs} backs"
        );
    }

    /// `flora-v2` 7.8's instrument: where a beach's acacia stands above the
    /// high water since 12.11. A one-degree sweep finds beach cells, then the
    /// finest cells within 40 m of each are searched for one whose far record
    /// and tier record both stand a tree on beach sand. Prints the first
    /// few, with the eye's `--at` (lat lon); run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore = "an instrument: prints where a beach acacia stands"]
    fn where_a_beach_acacia_stands() {
        let cfg = crate::planet::terrain_config();
        let flooded = 1 << crate::planet::terrain::FLOODED_BIT;
        let mut found = 0;
        let (mut spots, mut dry, mut far_trees, mut near_trees) = (0, 0, 0, 0);
        let mut highest = f32::MIN;
        'sweep: for lat in (-50..=50).map(|d| d as f32) {
            for lon in (-180..180).map(|d| d as f32) {
                let d = pbd_core::geo::direction(pbd_core::geo::LatLon {
                    lat: lat.to_radians(),
                    lon: lon.to_radians(),
                });
                let word = surface_code(d, surface_height(d));
                if (word >> 8) & 0xff != 1 {
                    continue;
                }
                spots += 1;
                let cells = Lattice::default().cells_in_band(
                    finest_level(),
                    d,
                    0.0,
                    40.0 / planet_radius(),
                );
                for local in &cells {
                    let dir = local.cell.direction;
                    let height = surface_height(dir);
                    let far = surface_code(dir, height);
                    if (far >> 8) & 0xff == 1 {
                        highest = highest.max(height);
                    }
                    if pbd_core::flora::tree_biome(far) != 1 || far & flooded != 0 {
                        continue;
                    }
                    dry += 1;
                    let column = pbd_core::column::generate_solid(cfg, dir);
                    let mut finest = vec![<crate::planet::GpuCell as bytemuck::Zeroable>::zeroed()];
                    finest[0].metadata[1] = far;
                    crate::planet::column::reconcile_surface(&mut finest, &[], 0, &column);
                    let near = finest[0].metadata[1];
                    let id = tree_id(local);
                    far_trees += usize::from(pbd_core::flora::grows_tree(&cfg.trees, id, far));
                    near_trees += usize::from(pbd_core::flora::grows_tree(&cfg.trees, id, near));
                    if pbd_core::flora::grows_tree(&cfg.trees, id, far)
                        && pbd_core::flora::grows_tree(&cfg.trees, id, near)
                    {
                        let at = pbd_core::geo::lat_lon(dir).degrees();
                        println!(
                            "BEACH_ACACIA at {:.4} {:.4}, top {height:.1} m, material {}",
                            at.0,
                            at.1,
                            near & 0xff
                        );
                        found += 1;
                        if found >= 6 {
                            break 'sweep;
                        }
                        break;
                    }
                }
            }
        }
        println!(
            "BEACH_ACACIA swept {spots} beach spots, {dry} dry beach cells near them, \
             {far_trees} far and {near_trees} tier records standing a tree; the highest \
             beach cell {highest:.2} m, the high water {:.2} m",
            crate::planet::terrain::high_water_m()
        );
        // 2026-11-18: none. Every beach cell tops out at 1 m, under the high
        // water (1.5 m), so 12.11 stands no tree on any beach (flora-v2 7.8).
        // From the swamps' version the beach's back stands them (12.13): the
        // dry cells behind the beach, which this sweep reads by `tree_biome`.
        let _ = found;
    }
}
