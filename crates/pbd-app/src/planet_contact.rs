//! Radial contact with the same immutable column records used by the GPU.
//! A small cube-map index seeds a walk over explicit five/six-edge neighbors;
//! gameplay never scans every column or reads geometry back from the GPU.
//!
//! Two tiers: the base level covers the globe, and the finest level's band
//! around the player, swapped in with each regeneration, is what a walker
//! actually stands on. A query inside the fine band walks the fine tier and
//! falls back to the base only where the fine set has no answer.

use super::lod::FineSet;
use super::{GpuCell, planet_radius, topology::DualCell};
use bevy::{math::DVec3, prelude::*};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

const INDEX_SIDE: usize = 32;
const INDEX_LEN: usize = 6 * INDEX_SIDE * INDEX_SIDE;

/// A radial intersection with one rendered cap, in the planet's local frame.
#[derive(Debug, Clone, Copy)]
pub struct SurfaceContact {
    /// Stable column identifier, including the twelve pentagons.
    pub cell_id: u32,
    /// Distance from the body center to the exact flat cap triangle, in metres.
    pub radius: f32,
    /// Outward normal of that triangle, rather than the smooth sphere normal.
    pub normal: Vec3,
    /// Explicit preview material ID (zero is ocean).
    pub biome: u32,
    /// Positive for water caps. The preview does not render a seabed beneath it.
    pub water_depth: f32,
    /// The SOLID ground: the seabed under a water cap, and `radius` itself
    /// everywhere else. `radius` is the surface an aircraft must clear and the
    /// rain lands on, which over water is the sea; a walker stands on this
    /// one, which is what lets them wade in and swim rather than walk on the
    /// sheet as if it were a floor.
    pub floor_radius: f32,
    /// `floor_radius` before its cast to f32 (`world-frames`): at a planet's
    /// radius an f32 holds half a millimetre, so a walker stood on a tilted
    /// facet by the f32 steps up and down a stair of half-millimetres. The
    /// walker stands on this one.
    pub floor_precise: f64,
}

/// What a body at one point stands between: the answer a walker reads. Inside
/// the column tier it is the column's own runs, so a cave has a floor and a
/// ceiling; everywhere else it is the heightfield's floor and open sky, so
/// nothing in the walker learns that two representations exist.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    /// Top of the solid run at or below the feet: what you stand on.
    pub floor_radius: f32,
    /// The floor in f64 (`SurfaceContact::floor_precise`).
    pub floor_precise: f64,
    /// Bottom of the solid run above that, if any: what you hit your head on.
    pub ceiling_radius: Option<f32>,
    /// Positive where the feet are under the sea.
    pub water_depth: f32,
}

/// One level's records and neighbour table. `u32::MAX` marks a neighbour the
/// set does not hold, which only the fine tier has.
struct Tier {
    columns: Records,
    neighbors: Links,
}

/// A tier's records: its own (the base), or the fine set's finest level read
/// in place (run 10: copied for every new set, 6 ms of each dug block and
/// each water tick on the main thread).
enum Records {
    Own(Arc<Vec<GpuCell>>),
    Fine(Arc<FineSet>),
}

impl std::ops::Deref for Records {
    type Target = [GpuCell];
    fn deref(&self) -> &[GpuCell] {
        match self {
            Records::Own(v) => v,
            Records::Fine(set) => &set.levels[3],
        }
    }
}

/// A tier's neighbour table, its own or the fine set's, as [`Records`].
enum Links {
    Own(Vec<[u32; 6]>),
    Fine(Arc<FineSet>),
}

impl std::ops::Deref for Links {
    type Target = [[u32; 6]];
    fn deref(&self) -> &[[u32; 6]] {
        match self {
            Links::Own(v) => v,
            Links::Fine(set) => &set.finest_neighbors,
        }
    }
}

impl Tier {
    /// Walk from `start` toward the cell containing `direction`, stepping
    /// across whichever edge the ray is outside of. `None` when the walk
    /// steps off the set or fails to converge.
    fn walk(&self, start: usize, direction: Vec3) -> Option<usize> {
        let ray = direction.as_dvec3();
        let mut id = start;
        for _ in 0..self.columns.len().min(4096) {
            let cell = &self.columns[id];
            let degree = cell.degree();
            let mut outside = None;
            let mut lowest = -1e-12;
            for side in 0..degree {
                let a = corner(cell, side);
                let b = corner(cell, (side + 1) % degree);
                let distance = a.cross(b).dot(ray);
                if distance < lowest {
                    lowest = distance;
                    outside = Some(side);
                }
            }
            match outside {
                Some(side) => {
                    let next = self.neighbors[id][side];
                    if next == u32::MAX {
                        return None;
                    }
                    id = next as usize;
                }
                None => return Some(id),
            }
        }
        None
    }

    /// The contact on cell `id` along `direction`. This matches the
    /// renderer's triangle fan, including terrace discontinuities and ocean
    /// caps. Callers decide whether water supports an actor.
    fn contact(&self, id: usize, direction: Vec3) -> SurfaceContact {
        let cell = &self.columns[id];
        let axis = Vec3::from_slice(&cell.direction_height[..3]);
        let height = cell.direction_height[3];
        let radius = planet_radius() + height.max(0.);
        let ray = direction.as_dvec3();
        let center = (axis * radius).as_dvec3();
        let axis = axis.as_dvec3();
        let degree = cell.degree();
        let mut best_side = 0;
        let mut best_score = f64::NEG_INFINITY;
        for side in 0..degree {
            let a = corner(cell, side);
            let b = corner(cell, (side + 1) % degree);
            // Once inside the polygon, these two radial half-planes identify
            // the corresponding wedge of its GPU triangle fan.
            let score = axis.cross(a).dot(ray).min(b.cross(axis).dot(ray));
            if score > best_score {
                best_score = score;
                best_side = side;
            }
        }
        // Multiply in f32 first, exactly as the vertex shader does, then use
        // f64 for the small edge differences at a four-kilometre world radius.
        let a = (corner(cell, best_side).as_vec3() * radius).as_dvec3();
        let b = (corner(cell, (best_side + 1) % degree).as_vec3() * radius).as_dvec3();
        let normal = (a - center).cross(b - center).normalize();
        SurfaceContact {
            cell_id: id as u32,
            radius: (normal.dot(center) / normal.dot(ray)) as f32,
            normal: normal.as_vec3(),
            biome: cell.metadata[1],
            water_depth: (-height).max(0.),
            floor_radius: (normal.dot(center) / normal.dot(ray)) as f32 - (-height).max(0.),
            floor_precise: normal.dot(center) / normal.dot(ray) - f64::from((-height).max(0.)),
        }
    }
}

/// The finest level around its anchor, with a tangent-plane grid of walk
/// seeds so a query starts within a few cells of its answer.
struct FineTier {
    tier: Tier,
    /// The set the tier came from, held for its columns: `locate` yields the
    /// finest record index, which is what the column tier's slots are keyed by.
    set: Arc<FineSet>,
    anchor: Vec3,
    cos_trusted: f32,
    tangent: Vec3,
    bitangent: Vec3,
    grid_m: f32,
    grid: HashMap<(i32, i32), u32>,
}

/// A fine tier built ahead of its landing (`PlanetContact::prepare_fine`).
pub struct PreparedFine(FineTier);

impl FineTier {
    fn new(set: &Arc<FineSet>) -> Self {
        let tier = Tier {
            columns: Records::Fine(set.clone()),
            neighbors: Links::Fine(set.clone()),
        };
        let anchor = set.anchor;
        let tangent = anchor.any_orthonormal_vector();
        let bitangent = anchor.cross(tangent);
        let grid_m = 3.0 * super::lod::tile_width_m(super::lod::finest_level());
        let mut fine = Self {
            tier,
            set: set.clone(),
            anchor,
            // Trust the fine tier one grid cell inside where it is complete.
            cos_trusted: (set.finest_radius() - grid_m / planet_radius()).cos(),
            tangent,
            bitangent,
            grid_m,
            grid: HashMap::new(),
        };
        for (id, cell) in fine.tier.columns.iter().enumerate() {
            let key = fine.key(Vec3::from_slice(&cell.direction_height[..3]));
            fine.grid.entry(key).or_insert(id as u32);
        }
        fine
    }

    fn key(&self, direction: Vec3) -> (i32, i32) {
        let t = direction.dot(self.tangent) * planet_radius() / self.grid_m;
        let b = direction.dot(self.bitangent) * planet_radius() / self.grid_m;
        (t.floor() as i32, b.floor() as i32)
    }

    fn locate(&self, direction: Vec3) -> Option<usize> {
        if direction.dot(self.anchor) < self.cos_trusted {
            return None;
        }
        let (t, b) = self.key(direction);
        // The bucket, then its ring, so a bucket the cells' centres skipped
        // still finds a seed one cell over.
        let seed = (0..9).find_map(|n| self.grid.get(&(t + n % 3 - 1, b + n / 3 - 1)).copied())?;
        self.tier.walk(seed as usize, direction)
    }
}

/// CPU contact authority shares the immutable renderer upload without copying
/// it. The base tier adds six neighbour IDs per cell and a 24 KiB spatial seed
/// table; the fine tier is rebuilt with each fine set. None of it enters the
/// render world.
#[derive(Resource)]
pub struct PlanetContact {
    coarse: Tier,
    seeds: Box<[u32]>,
    fine: Option<FineTier>,
}

impl PlanetContact {
    pub(super) fn new(columns: Arc<Vec<GpuCell>>, cells: &[DualCell]) -> Self {
        let neighbors = cells
            .iter()
            .map(|cell| {
                let mut ids = [u32::MAX; 6];
                for (id, neighbor) in ids.iter_mut().zip(&cell.neighbors) {
                    *id = *neighbor as u32;
                }
                ids
            })
            .collect();
        let mut seeds = vec![u32::MAX; INDEX_LEN];
        let mut scores = vec![f32::NEG_INFINITY; INDEX_LEN];
        for (id, cell) in cells.iter().enumerate() {
            let bin = bin_index(cell.direction);
            let score = cell.direction.dot(bin_direction(bin));
            if score > scores[bin] {
                scores[bin] = score;
                seeds[bin] = id as u32;
            }
        }
        // Low-resolution test planets leave some bins empty. Original icosahedron
        // vertices keep even those seeds in the correct hemisphere without an
        // exhaustive scan. Production bins are all occupied.
        for (bin, seed) in seeds.iter_mut().enumerate() {
            if *seed == u32::MAX {
                let direction = bin_direction(bin);
                *seed = (0..12)
                    .max_by(|&a, &b| {
                        cells[a]
                            .direction
                            .dot(direction)
                            .total_cmp(&cells[b].direction.dot(direction))
                    })
                    .expect("a closed dual sphere contains twelve original vertices")
                    as u32;
            }
        }
        Self {
            coarse: Tier {
                columns: Records::Own(columns),
                neighbors: Links::Own(neighbors),
            },
            seeds: seeds.into_boxed_slice(),
            fine: None,
        }
    }

    /// Swap in the finest level of a fine set as the tier a walker stands on.
    /// Whether the fine tier was built from `set`: a record index from
    /// `finest_cell` indexes that set's records and no other. A new set lands
    /// here the moment it is ready and in `PlanetFine` a frame later (a
    /// command), and for that frame an index from one indexed the other: past
    /// its end, once sets began to differ in size with the player's height.
    pub fn serves(&self, set: &Arc<FineSet>) -> bool {
        self.fine
            .as_ref()
            .is_some_and(|fine| Arc::ptr_eq(&fine.set, set))
    }

    /// Build the fine tier for `set` anywhere, off the main thread: it copies
    /// the finest records and grids them, about 6 ms at ground level, which
    /// was a hitch on every landing while walking (`far-side-flight`).
    pub fn prepare_fine(set: &Arc<FineSet>) -> PreparedFine {
        PreparedFine(FineTier::new(set))
    }

    /// Swap in a tier built by `prepare_fine`.
    pub fn set_prepared(&mut self, prepared: PreparedFine) {
        self.fine = Some(prepared.0);
    }

    pub fn set_fine(&mut self, set: &Arc<FineSet>) {
        self.fine = Some(FineTier::new(set));
    }

    /// Take `relit`, a copy of `from` with its light field re-baked
    /// (`switch_dusk_lamps`), as the set this tier answers for. A relight
    /// changes the light and nothing the tier was built from, so no rebuild
    /// is needed (`lamps-and-lanterns` decision 13). Refused, `false`, where
    /// the tier was built from another set: a landing replaces it anyway.
    pub fn relit(&mut self, from: &Arc<FineSet>, relit: &Arc<FineSet>) -> bool {
        match self.fine.as_mut() {
            Some(fine) if Arc::ptr_eq(&fine.set, from) => {
                fine.set = relit.clone();
                true
            }
            _ => false,
        }
    }

    /// What a body whose FEET are at `feet` stands between. One function
    /// decides column tier or heightfield, which is the whole of how the
    /// walker gets a ceiling without learning where ceilings come from.
    /// Which finest-level record a direction falls in, when the fine tier is
    /// resident there. The walk is the same one the walker's own contact uses,
    /// so a ray and a pair of feet can never disagree about which cell they
    /// are over.
    pub fn finest_cell(&self, direction: Vec3) -> Option<usize> {
        self.fine.as_ref()?.locate(direction)
    }

    /// The finest record in `direction` when the fine tier is resident
    /// there: what the near tier draws (its tree roll and surface word).
    pub fn finest_record(&self, direction: Vec3) -> Option<&crate::planet::GpuCell> {
        let fine = self.fine.as_ref()?;
        let index = fine.locate(direction)?;
        fine.set.finest_records().get(index)
    }

    /// The key of the finest cell in `direction`, read from the set this
    /// tier was built from. A cell's key is the same in every set, so this
    /// answers even while the tier lags a newer set (just after an edit).
    pub fn finest_key(&self, direction: Vec3) -> Option<u32> {
        let fine = self.fine.as_ref()?;
        let index = fine.locate(direction)?;
        fine.set
            .finest_records()
            .get(index)
            .map(|record| record.key())
    }

    /// A capture's bank (`swimming` 4, `--climb-out`): on the resident
    /// column tier within `radius_m` of `near`, the finest cell nearest it
    /// whose water stands at least `deep` metres over its bed, beside a dry
    /// cell whose top stands `rise` metres over that water's layer top. The
    /// two cells' centres as directions, the water's first. A measurement of
    /// the generated ground for a scripted shot, not a gameplay query.
    pub fn bank_near(
        &self,
        near: Vec3,
        radius_m: f32,
        deep: f32,
        rise: std::ops::RangeInclusive<f32>,
    ) -> Option<(Vec3, Vec3)> {
        use pbd_core::column::layer_altitude;
        let fine = self.fine.as_ref()?;
        let near = near.try_normalize()?;
        let centre = |i: usize| Vec3::from_slice(&fine.tier.columns[i].direction_height[..3]);
        let top = |i: usize| {
            fine.set
                .columns
                .column(i)
                .and_then(|c| c.surface().map(|s| (c, layer_altitude(s) + 1.0)))
        };
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for i in 0..fine.tier.columns.len() {
            let distance = (centre(i) - near).length() * planet_radius();
            if distance > radius_m || best.is_some_and(|(d, _, _)| d <= distance) {
                continue;
            }
            let Some((column, bed)) = top(i) else {
                continue;
            };
            let Some(water) = column.water_surface(bed + 0.5) else {
                continue;
            };
            if water - bed < deep {
                continue;
            }
            let degree = fine.tier.columns[i].degree();
            for &n in &fine.tier.neighbors[i][..degree] {
                if n == u32::MAX {
                    continue;
                }
                let n = n as usize;
                let Some((bank, ground)) = top(n) else {
                    continue;
                };
                if bank.water_surface(ground + 0.5).is_none() && rise.contains(&(ground - water)) {
                    best = Some((distance, centre(i), centre(n)));
                    break;
                }
            }
        }
        best.map(|(_, water, bank)| (water, bank))
    }

    /// The water at a body-local point by the column there: `None` off the
    /// tier (the height field answers), `Some(None)` where the column holds
    /// no water at that height, `Some(Some(top))` the altitude of the top of
    /// the water the point is in (`water-flow` E1: a flowing cell's own level).
    pub fn column_water(&self, point: Vec3) -> Option<Option<f32>> {
        let direction = point.try_normalize()?;
        let fine = self.fine.as_ref()?;
        let id = fine.locate(direction)?;
        let column = fine.set.columns.column(id)?;
        Some(column.water_surface(point.length() - planet_radius()))
    }

    /// [`Self::column_water`], at the surface the water is DRAWN at: a
    /// flowing top is drawn through its corners, up to a layer's share over
    /// the cell's own level (`water_flow::drawn_top_m`), or under it in a
    /// full river (design 42p), and a craft floats on what is seen (`craft-lighting`: a raft rode with its deck under the
    /// drawn river, 20 cm over the column's level).
    pub fn drawn_water(&self, point: Vec3) -> Option<Option<f32>> {
        let direction = point.try_normalize()?;
        let fine = self.fine.as_ref()?;
        let id = fine.locate(direction)?;
        let column = fine.set.columns.column(id)?;
        let Some(surface) = column.water_surface(point.length() - planet_radius()) else {
            return Some(None);
        };
        let drawn = pbd_core::column::layer_at(surface - 1e-3)
            .zip(fine.set.columns.slot(id))
            .and_then(|(top, slot)| crate::water_flow::drawn_top_m(&fine.set.columns, slot, top));
        // A full river is drawn up to `STILL_DROP` under its level
        // (`townsfolk` design 42p): a craft rides that drawn top.
        let floor = surface - crate::water_flow::STILL_DROP;
        Some(Some(drawn.unwrap_or(surface).max(floor)))
    }

    /// A capture's measure of the water round `feet` (body-local; `townsfolk`
    /// design 42p, a measuring instrument): the feet's altitude, and at the
    /// feet and six points `reach_m` round them the rule's water top and the
    /// drawn top under the feet (from a metre over them down to five under),
    /// metres over the radius, `None` where there is none.
    pub fn water_probe(&self, feet: Vec3, reach_m: f32) -> (f32, Vec<Option<(f32, f32)>>) {
        let up = feet.normalize_or(Vec3::Y);
        let alt = feet.length() - planet_radius();
        let east = Vec3::Y.cross(up).normalize_or(Vec3::X);
        let north = up.cross(east);
        let mut out = Vec::new();
        for k in 0..7 {
            let d = if k == 0 {
                up
            } else {
                let a = (60.0 * (k - 1) as f32).to_radians();
                (up * planet_radius() + (east * a.cos() + north * a.sin()) * reach_m).normalize()
            };
            let mut h = alt + 1.0;
            let mut found = None;
            while h > alt - 5.0 {
                if let Some(Some(top)) = self.column_water(d * (planet_radius() + h)) {
                    let drawn = self.drawn_water(d * (planet_radius() + h)).flatten();
                    found = Some((top, drawn.unwrap_or(f32::NAN)));
                    break;
                }
                h -= 0.1;
            }
            out.push(found);
        }
        (alt, out)
    }

    /// The material at a body-local point by the column there: `None` off
    /// the tier. The shade march's question (`survival-mode` design 13).
    pub fn column_material(&self, point: Vec3) -> Option<pbd_core::terrain::Material> {
        let direction = point.try_normalize()?;
        let fine = self.fine.as_ref()?;
        let id = fine.locate(direction)?;
        let column = fine.set.columns.column(id)?;
        let layer = pbd_core::column::layer_at(point.length() - planet_radius())?;
        Some(column.material(layer))
    }

    /// Whether `point` (body-local) is over a column of the tier: what the
    /// river walk logs as on or off the tier.
    pub fn on_tier(&self, point: Vec3) -> bool {
        self.column_water(point).is_some()
    }

    pub fn stand(&self, feet: Vec3) -> Stand {
        self.stand_by(feet, false)
    }

    /// [`PlanetContact::stand`] for the player's own body: a chest or a
    /// workbench is walked through (`Column::player_contact`, owner
    /// 2026-12-05), where a creature, a drop or a cart still meets it.
    pub fn stand_player(&self, feet: Vec3) -> Stand {
        self.stand_by(feet, true)
    }

    fn stand_by(&self, feet: Vec3, player: bool) -> Stand {
        let direction = feet.try_normalize().unwrap_or(Vec3::Y);
        let surface = self.sample(direction);
        let mut stand = Stand {
            floor_radius: surface.floor_radius,
            floor_precise: surface.floor_precise,
            ceiling_radius: None,
            water_depth: surface.water_depth,
        };
        let Some(fine) = &self.fine else {
            return stand;
        };
        let Some(id) = fine.locate(direction) else {
            return stand;
        };
        let altitude = feet.length() - planet_radius();
        let Some(column) = fine.set.columns.column(id) else {
            // Off the tier, the river band's water (`river-cache` design 14):
            // a walker in a river past the tier swims it, as it would on the
            // tier, rather than walking its bed under the water.
            let key = fine.set.levels[3].get(id).map(|c| c.key());
            if let Some(&top) = key.and_then(|k| fine.set.river.tops.get(&k)) {
                let floor = stand.floor_radius - planet_radius();
                if top > floor && altitude < top {
                    stand.water_depth = top - floor;
                }
            }
            return stand;
        };
        let contact = if player {
            column.player_contact(altitude)
        } else {
            column.contact(altitude)
        };
        if let Some(floor) = contact.floor {
            // A run's top is the drawn face over it - the cap at the surface,
            // the cave floor below - because the column and the record read
            // one `surface_m`. A walker stands on exactly what it can see.
            stand.floor_radius = planet_radius() + floor;
            stand.floor_precise = f64::from(planet_radius()) + f64::from(floor);
        }
        stand.ceiling_radius = contact.ceiling.map(|c| planet_radius() + c);
        // And the water, which the column knows and the height field only
        // guesses: a cell under the sea is wet at every depth to a height
        // field, so a walker in a cave carved under land below sea level was
        // told to swim in air. Inside the tier the column answers; outside it
        // there are no caves, so the height field's answer above stands.
        stand.water_depth = match (contact.water, contact.floor) {
            (Some(surface), Some(floor)) => (surface - floor).max(0.0),
            _ => 0.0,
        };
        stand
    }

    /// Whether rain reaches a body-local `point`: nothing solid stands above it.
    /// Inside the column tier this is the column's own answer
    /// (`Column::open_to_sky`), so a cave, an overhang and a block the player
    /// put overhead all keep the rain off. Outside it there are no caves and
    /// nothing overhangs, so a point is open when it is above the drawn cap.
    pub fn open_to_sky(&self, point: Vec3) -> bool {
        let direction = point.try_normalize().unwrap_or(Vec3::Y);
        let altitude = point.length() - planet_radius();
        if let Some(fine) = &self.fine
            && let Some(id) = fine.locate(direction)
            && let Some(column) = fine.set.columns.column(id)
        {
            return column.open_to_sky(altitude);
        }
        point.length() >= self.sample(direction).radius - 1e-3
    }

    /// Whether the sea's surface reaches the finest cell under `direction`
    /// (`planet::column::sea_reached`, `ocean-environments` B22):
    /// the mark the sheet is listed by. `false` off the column tier.
    pub fn sea_reached(&self, direction: Vec3) -> bool {
        let direction = direction.try_normalize().unwrap_or(Vec3::Y);
        self.fine.as_ref().is_some_and(|fine| {
            fine.locate(direction)
                .and_then(|id| fine.set.finest_records().get(id))
                .is_some_and(super::column::sea_reached)
        })
    }

    /// The base level's records, which tests and the spawn walk read.
    #[cfg(test)]
    fn columns(&self) -> &[GpuCell] {
        &self.coarse.columns[..]
    }

    /// Query a unit ray or any finite body-local position. Inside the fine
    /// band this is the tile a player stands on; elsewhere the base level.
    pub fn sample(&self, direction: Vec3) -> SurfaceContact {
        let direction = direction.try_normalize().unwrap_or(Vec3::Y);
        if let Some(fine) = &self.fine
            && let Some(id) = fine.locate(direction)
        {
            return fine.tier.contact(id, direction);
        }
        let id = self.locate(direction);
        self.coarse.contact(id, direction)
    }

    /// Deterministic breadth-first search for a dry base cap near the
    /// requested ray. Intended for spawning/resetting, not the per-tick path.
    pub fn find_land_near(&self, direction: Vec3) -> Vec3 {
        let direction = direction.try_normalize().unwrap_or(Vec3::Y);
        let start = self.locate(direction);
        let columns = &self.coarse.columns;
        let mut seen = vec![false; columns.len()];
        let mut pending = VecDeque::from([start]);
        seen[start] = true;
        while let Some(id) = pending.pop_front() {
            let cell = &columns[id];
            if cell.direction_height[3] >= 0. {
                return Vec3::from_slice(&cell.direction_height[..3]);
            }
            for &neighbor in &self.coarse.neighbors[id][..cell.degree()] {
                let neighbor = neighbor as usize;
                if !seen[neighbor] {
                    seen[neighbor] = true;
                    pending.push_back(neighbor);
                }
            }
        }
        // The temperate preview contains land. A future wholly oceanic planet
        // will explicitly choose a swimming or vessel spawn instead.
        direction
    }

    /// The centre of the nearest dry base cap to `direction`, breadth first
    /// over the caps as [`Self::find_land_near`] searches, that `good`
    /// accepts; `None` within `max_cells` caps. For spawning, not the
    /// per-tick path.
    pub fn find_cap_near(
        &self,
        direction: Vec3,
        max_cells: usize,
        good: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let direction = direction.try_normalize().unwrap_or(Vec3::Y);
        let start = self.locate(direction);
        let columns = &self.coarse.columns;
        let mut seen = vec![false; columns.len()];
        let mut pending = VecDeque::from([start]);
        seen[start] = true;
        let mut visited = 0;
        while let Some(id) = pending.pop_front() {
            visited += 1;
            if visited > max_cells {
                return None;
            }
            let cell = &columns[id];
            let centre = Vec3::from_slice(&cell.direction_height[..3]);
            if cell.direction_height[3] >= 0. && good(centre) {
                return Some(centre);
            }
            for &neighbor in &self.coarse.neighbors[id][..cell.degree()] {
                let neighbor = neighbor as usize;
                if !seen[neighbor] {
                    seen[neighbor] = true;
                    pending.push_back(neighbor);
                }
            }
        }
        None
    }

    fn locate(&self, direction: Vec3) -> usize {
        self.coarse
            .walk(self.seeds[bin_index(direction)] as usize, direction)
            .expect("closed planet contact traversal did not converge")
    }

    /// Builds the same topology and GPU records as the live planet at a smaller
    /// resolution for physical movement and contact regression tests.
    #[cfg(test)]
    pub(crate) fn test_planet(subdivisions: u32) -> Self {
        let cells = super::topology::dual_sphere(subdivisions);
        Self::new(Arc::new(super::lod::base_records(&cells)), &cells)
    }

    /// The test planet and the centre of an inland cell on it. A cap is flat
    /// and its centre is many metres from any edge at these subdivisions, so a
    /// test about gravity measures gravity and not the terrace the generator
    /// happened to put under the spawn it searched for.
    #[cfg(test)]
    pub(crate) fn test_flat_land(subdivisions: u32) -> (Self, Vec3) {
        let cells = super::topology::dual_sphere(subdivisions);
        let columns = Arc::new(super::lod::base_records(&cells));
        let inland = cells
            .iter()
            .enumerate()
            .find(|(id, cell)| {
                columns[*id].direction_height[3] >= 4.0
                    && cell
                        .neighbors
                        .iter()
                        .all(|&n| columns[n].direction_height[3] >= 0.0)
            })
            .map(|(_, cell)| cell.direction)
            .expect("an inland cell on the test planet");
        (Self::new(columns, &cells), inland)
    }

    /// A real generated terrace for motor regressions: the start lies 0.6 m
    /// inside its lower dry cap, and the unit tangent points through the shared
    /// edge toward a dry cap between 6 and 24 m higher. No test-only geometry or
    /// resampled continuous heights substitute for the renderer's columns.
    #[cfg(test)]
    pub(crate) fn test_terrace() -> (Self, Vec3, Vec3) {
        Self::test_rise(6. ..=24.)
    }

    /// A real generated rise of `rise` metres between two dry caps, as
    /// [`Self::test_terrace`] finds its terrace: one terrain layer for the
    /// auto-step tests (`player-settings`).
    #[cfg(test)]
    pub(crate) fn test_rise(rise_m: std::ops::RangeInclusive<f32>) -> (Self, Vec3, Vec3) {
        let cells = super::topology::dual_sphere(5);
        let columns = Arc::new(super::lod::base_records(&cells));
        let contact = Self::new(columns.clone(), &cells);
        for (id, cell) in cells.iter().enumerate() {
            let lower_height = columns[id].direction_height[3];
            if lower_height < 0. {
                continue;
            }
            for (side, &neighbor) in cell.neighbors.iter().enumerate() {
                let rise = columns[neighbor].direction_height[3] - lower_height;
                if !rise_m.contains(&rise) {
                    continue;
                }
                let a = cell.corners[side];
                let b = cell.corners[(side + 1) % cell.corners.len()];
                let edge = (a + b).normalize();
                let inward = a.cross(b).normalize();
                let angle = 0.6 / (planet_radius() + lower_height);
                let start = (edge * angle.cos() + inward * angle.sin()).normalize();
                let higher_ray = (edge * angle.cos() - inward * angle.sin()).normalize();
                let heading = (-inward + start * inward.dot(start)).normalize();
                let lower = contact.sample(start);
                let higher = contact.sample(higher_ray);
                assert_eq!(lower.cell_id, id as u32);
                assert_eq!(higher.cell_id, neighbor as u32);
                assert_eq!(lower.water_depth, 0.);
                assert_eq!(higher.water_depth, 0.);
                assert!(higher.radius - lower.radius > rise_m.start() - 0.5);
                assert!(heading.dot(start).abs() < 1e-5);
                return (contact, start, heading);
            }
        }
        panic!("seeded preview should contain a dry rise of {rise_m:?} m");
    }
}

fn corner(cell: &GpuCell, side: usize) -> DVec3 {
    Vec3::from_slice(&cell.corners[side][..3]).as_dvec3()
}

fn bin_index(direction: Vec3) -> usize {
    let a = direction.abs();
    let (face, u, v) = if a.x >= a.y && a.x >= a.z {
        (
            usize::from(direction.x < 0.),
            direction.y / a.x,
            direction.z / a.x,
        )
    } else if a.y >= a.z {
        (
            2 + usize::from(direction.y < 0.),
            direction.x / a.y,
            direction.z / a.y,
        )
    } else {
        (
            4 + usize::from(direction.z < 0.),
            direction.x / a.z,
            direction.y / a.z,
        )
    };
    let index =
        |value: f32| (((value + 1.) * 0.5 * INDEX_SIDE as f32) as usize).min(INDEX_SIDE - 1);
    face * INDEX_SIDE * INDEX_SIDE + index(v) * INDEX_SIDE + index(u)
}

fn bin_direction(bin: usize) -> Vec3 {
    let face = bin / (INDEX_SIDE * INDEX_SIDE);
    let u = ((bin % INDEX_SIDE) as f32 + 0.5) / INDEX_SIDE as f32 * 2. - 1.;
    let v = ((bin / INDEX_SIDE % INDEX_SIDE) as f32 + 0.5) / INDEX_SIDE as f32 * 2. - 1.;
    let sign = if face.is_multiple_of(2) { 1. } else { -1. };
    match face / 2 {
        0 => Vec3::new(sign, u, v),
        1 => Vec3::new(u, sign, v),
        _ => Vec3::new(u, v, sign),
    }
    .normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real chamber in a generated tier keeps the rain off: an eye standing
    /// on its floor is sheltered, the ground on the hill over it is open, and
    /// so is a point above the cap off the tier, where nothing overhangs.
    #[test]
    fn a_cave_is_sheltered_and_the_hill_over_it_is_not() {
        use pbd_core::column::layer_altitude;
        let mut terrain = PlanetContact::test_planet(5);
        let anchor = terrain.find_land_near(Vec3::new(0.8776, 0.4794, 0.0).normalize());
        let set = Arc::new(super::super::lod::generate_fine(
            anchor,
            &crate::config::ColumnSettings::default(),
            &pbd_core::edits::Edits::new(),
        ));
        terrain.set_fine(&set);
        let records = set.finest_records();
        let mut checked = 0;
        for (index, &slot) in set.columns.slots.iter().enumerate() {
            if slot == usize::MAX {
                continue;
            }
            let column = &set.columns.columns[slot];
            let direction = Vec3::from_slice(&records[index].direction_height[..3]);
            let surface = layer_altitude(column.surface().unwrap()) + 1.0;
            let runs = column.drawn_runs();
            for pair in runs.windows(2) {
                let floor = layer_altitude(pair[0].to);
                let roof = layer_altitude(pair[1].from);
                if roof - floor < 2.0 {
                    continue;
                }
                let eye =
                    direction * (planet_radius() + floor + 1.6).min(planet_radius() + roof - 0.1);
                assert!(
                    !terrain.open_to_sky(eye),
                    "an eye in a cave at {floor} m is under rock"
                );
                assert!(!terrain.open_to_sky(direction * (planet_radius() + floor)));
                checked += 1;
            }
            assert!(terrain.open_to_sky(direction * (planet_radius() + surface + 1.6)));
        }
        assert!(checked > 0, "the tier should hold at least one chamber");
        let far = -anchor;
        let cap = terrain.sample(far).radius;
        assert!(terrain.open_to_sky(far * (cap + 1.6)));
        assert!(!terrain.open_to_sky(far * (cap - 1.0)));
    }

    #[test]
    fn contact_matches_actual_uploaded_fan_triangles_including_pentagons() {
        let contact = PlanetContact::test_planet(3);
        let mut pentagons = 0;
        for (id, cell) in contact.columns().iter().enumerate() {
            let axis = Vec3::from_slice(&cell.direction_height[..3]);
            let radius = planet_radius() + cell.direction_height[3].max(0.);
            let degree = cell.degree();
            pentagons += usize::from(degree == 5);
            for side in 0..degree {
                let a = corner(cell, side).as_vec3() * radius;
                let b = corner(cell, (side + 1) % degree).as_vec3() * radius;
                // A barycentric point lies on the actual cap, not on the
                // normalized smooth sphere or an independently sampled height.
                let point = axis * radius * 0.2 + a * 0.3 + b * 0.5;
                let sample = contact.sample(point);
                assert_eq!(sample.cell_id, id as u32);
                assert!((sample.radius - point.length()).abs() < 0.002);
                assert!(sample.normal.dot(axis) > 0.99);
                assert_eq!(sample.biome, cell.metadata[1]);
            }
        }
        assert_eq!(pentagons, 12);
    }

    #[test]
    fn raised_cell_boundaries_report_real_step_height_without_interpolation() {
        let cells = super::super::topology::dual_sphere(3);
        let mut columns = super::super::lod::base_records(&cells);
        for cell in &mut columns {
            cell.direction_height[3] = 0.;
            cell.metadata[1] = 2;
        }
        // An original icosahedron vertex is a pentagon; use it as the high cap
        // and test both sides of every wall surrounding it.
        columns[0].direction_height[3] = 6.;
        let contact = PlanetContact::new(Arc::new(columns), &cells);
        let raised = &cells[0];
        for side in 0..raised.corners.len() {
            let edge = (raised.corners[side] + raised.corners[(side + 1) % raised.corners.len()])
                .normalize();
            let inside = edge.lerp(raised.direction, 0.001).normalize();
            let outside = edge
                .lerp(cells[raised.neighbors[side]].direction, 0.001)
                .normalize();
            let high = contact.sample(inside);
            let low = contact.sample(outside);
            assert_eq!(high.cell_id, 0);
            assert_eq!(low.cell_id, raised.neighbors[side] as u32);
            assert!((high.radius - low.radius - 6.).abs() < 0.01);
        }
    }

    #[test]
    fn cube_index_seams_poles_and_water_spawn_remain_valid() {
        let contact = PlanetContact::test_planet(3);
        for bin in 0..INDEX_LEN {
            let ray = bin_direction(bin);
            assert_eq!(bin_index(ray), bin);
            let sample = contact.sample(ray);
            assert!(sample.radius.is_finite() && sample.normal.is_finite());
        }
        for ray in [
            Vec3::Y,
            -Vec3::Y,
            Vec3::X,
            -Vec3::X,
            Vec3::Z,
            -Vec3::Z,
            Vec3::ONE,
        ] {
            assert!(contact.sample(ray).radius.is_finite());
        }
        let ocean = contact
            .columns()
            .iter()
            .find(|c| c.direction_height[3] < 0.)
            .unwrap();
        let ray = Vec3::from_slice(&ocean.direction_height[..3]);
        assert!(contact.sample(ray).water_depth > 0.);
        let dry_ray = contact.find_land_near(ray);
        assert_eq!(contact.sample(dry_ray).water_depth, 0.);
        assert_ne!(contact.sample(dry_ray).biome, 0);
    }

    #[test]
    fn production_resolution_keeps_millimetre_contact_accuracy() {
        let contact = PlanetContact::test_planet(8);
        for id in (0..12).chain((12..contact.columns().len()).step_by(9973)) {
            let cell = &contact.columns()[id];
            let radius = planet_radius() + cell.direction_height[3].max(0.);
            let center = Vec3::from_slice(&cell.direction_height[..3]) * radius;
            for side in 0..cell.degree() {
                let a = corner(cell, side).as_vec3() * radius;
                let b = corner(cell, (side + 1) % cell.degree()).as_vec3() * radius;
                let point = center * 0.2 + a * 0.3 + b * 0.5;
                let sample = contact.sample(point);
                assert_eq!(sample.cell_id, id as u32);
                assert!((sample.radius - point.length()).abs() < 0.002);
            }
        }
        // Hit every index bin, including the cube face boundaries and poles.
        for bin in 0..INDEX_LEN {
            assert!(contact.sample(bin_direction(bin)).radius.is_finite());
        }
    }

    /// A relight keeps the contact serving (`lamps-and-lanterns` decision
    /// 13): after the dusk re-bake swaps the set for a relit copy, the
    /// contact serves the copy and answers the same cells, and it refuses a
    /// relight of a set it was not built from.
    #[test]
    fn a_relit_set_is_still_served() {
        let mut contact = PlanetContact::test_planet(5);
        let anchor = contact.find_land_near(Vec3::new(0.8776, 0.4794, 0.0));
        let set = Arc::new(super::super::lod::generate_fine(
            anchor,
            &crate::config::ColumnSettings::default(),
            &pbd_core::edits::Edits::new(),
        ));
        contact.set_fine(&set);
        let before = contact.finest_cell(anchor);
        let mut copy = (*set).clone();
        copy.columns.set_dusk(!set.columns.dusk());
        let relit = Arc::new(copy);
        assert!(
            !contact.serves(&relit),
            "the bug: a relit copy is not served"
        );
        assert!(contact.relit(&set, &relit));
        assert!(contact.serves(&relit));
        assert_eq!(contact.finest_cell(anchor), before, "the same cells");
        let stranger = Arc::new((*set).clone());
        assert!(
            !contact.relit(&stranger, &set),
            "not a set it was built from"
        );
        assert!(contact.serves(&relit));
    }

    /// Inside the fine band a query lands on a finest-level cell, which is a
    /// different, smaller tile than the base gives for the same ray, and the
    /// two tiers agree on which side of the sea the ray is.
    #[test]
    fn the_fine_tier_answers_inside_its_band_and_the_base_outside() {
        let mut contact = PlanetContact::test_planet(5);
        let anchor = contact.find_land_near(Vec3::new(0.8776, 0.4794, 0.0));
        let set = Arc::new(super::super::lod::generate_fine(
            anchor,
            &crate::config::ColumnSettings::default(),
            &pbd_core::edits::Edits::new(),
        ));
        let base = contact.sample(anchor);
        contact.set_fine(&set);
        let fine = contact.sample(anchor);
        assert_ne!(fine.cell_id, base.cell_id);
        assert_eq!(fine.water_depth > 0., base.water_depth > 0.);
        let fine_cell = &set.levels[3][fine.cell_id as usize];
        assert!(Vec3::from_slice(&fine_cell.direction_height[..3]).dot(anchor) > 0.9999);
        // Every ray inside the trusted radius resolves on the fine tier.
        let tangent = anchor.any_orthonormal_vector();
        for k in 0..200 {
            let angle = k as f32 * 0.0314;
            let reach = (k as f32 / 200.0) * 320.0 / planet_radius();
            let ray = (anchor * reach.cos()
                + (tangent * angle.cos() + anchor.cross(tangent) * angle.sin()) * reach.sin())
            .normalize();
            let sample = contact.sample(ray);
            assert!(sample.radius.is_finite());
            assert!((sample.cell_id as usize) < set.levels[3].len());
        }
        // Far from the anchor the base answers, on a base cell id.
        let far = contact.sample(-anchor);
        assert!((far.cell_id as usize) < contact.columns().len());
    }
}
