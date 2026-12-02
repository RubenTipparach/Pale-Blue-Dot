//! Solaria's farms (`intro-cutscene` design 23y, Solaria's settlements):
//! where a garden world's farms are, which of their plots a direction is in,
//! and what stands on each farm.
//!
//! Everything here is derived from the world's seed, its generator's
//! [`Farms`] and `assets/config/solaria_towns.ron`, and never saved. A farm
//! is a jittered scatter in planet metres, as the craters are: at most one a
//! grid cell, standing where its middle is dry grassland. Its plan is a grid
//! of plots in its tangent plane round a yard; a field plot's grass is tilled
//! in the generator's own tops ([`Farms::tilled`], read by
//! [`crate::planet_gen::top_material`]), so the fields are ground and read
//! from orbit. What stands on a farm ([`lay`]) is the app's to draw.

use crate::planet_gen::{self, Biome, TerrainConfig};
use crate::scatter::{hash, roll};
use glam::{IVec3, Vec2, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// A garden world's farms: generator data (`TerrainConfig::farms`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farms {
    /// The scatter's grid spacing, metres: at most one farm a grid cell.
    pub spacing_m: f32,
    /// The share of grid cells that hold a farm (before the ground is asked).
    pub chance: f32,
    /// A plot's size along the farm's own east and north, metres.
    pub plot_m: (f32, f32),
    /// The lane between two plots, metres.
    pub lane_m: f32,
    /// Plots across and along: the middle two by two are the yard.
    pub cols: u32,
    pub rows: u32,
    /// The shares of the plots that are fields, orchards and solar fields;
    /// the rest are left wild.
    pub field_share: f32,
    pub orchard_share: f32,
    pub solar_share: f32,
}

impl Farms {
    /// Solaria v3's farms: a farm in 85 of 100 cells of a 400 m grid, its
    /// middle in the cell's middle two fifths so no two farms overlap, of
    /// four by four plots of 40 by 30 m round a yard of the middle four.
    pub const SOLARIA: Self = Self {
        spacing_m: 400.0,
        chance: 0.85,
        plot_m: (40.0, 30.0),
        lane_m: 4.0,
        cols: 4,
        rows: 4,
        field_share: 0.65,
        orchard_share: 0.15,
        solar_share: 0.15,
    };
}

/// A farm: its middle (a unit direction), its turn about its up from its
/// east, its own seed, and its grid cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Farm {
    pub centre: Vec3,
    pub turn: f32,
    pub seed: u32,
    pub cell: IVec3,
}

/// What a plot of a farm is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotKind {
    /// The middle plots: the hamlet.
    Yard,
    /// A field of one crop, by its roll (an index into the data's crops).
    Field {
        crop: u32,
    },
    Orchard,
    Solar,
    /// Left as the world grew it.
    Wild,
}

/// Where a direction is on a farm: the farm, its plot (column, row) and
/// kind, and the point in the farm's own plane, metres (its east and north
/// turned by its turn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotAt {
    pub farm: Farm,
    pub col: u32,
    pub row: u32,
    pub kind: PlotKind,
    pub local: Vec2,
}

const FARM_SALT: u32 = 0xFA2A_5EED;
/// How far round its plots a farm is cleared of wild trees, m: its
/// aqueduct runs 3 m off its plots' long side.
pub const MARGIN_M: f32 = 8.0;

fn world_word(cfg: &TerrainConfig) -> u32 {
    hash((cfg.seed ^ (cfg.seed >> 32)) as u32 ^ FARM_SALT)
}

fn cell_word(world: u32, c: IVec3) -> u32 {
    hash(
        world
            ^ (c.x as u32).wrapping_mul(0x9e37_79b9)
            ^ (c.y as u32).wrapping_mul(0x85eb_ca6b)
            ^ (c.z as u32).wrapping_mul(0xc2b2_ae35),
    )
}

/// Whether a farm's middle stands on dry grassland (the fields or the
/// jungle, whose trees are cleared off a farm) that is not steep across its
/// yard: cached by world and grid cell, as every cell of the ground asks it.
fn grassland(cfg: &TerrainConfig, cell: IVec3, centre: Vec3) -> bool {
    static CACHE: OnceLock<RwLock<HashMap<(u64, IVec3), bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = (cfg.seed ^ cfg.radius_m.to_bits() as u64, cell);
    if let Some(&v) = cache.read().expect("farm cache").get(&key) {
        return v;
    }
    let h = planet_gen::surface_altitude(cfg, centre);
    let v = h > cfg.sea_level_m + cfg.beach_band_m + 1.0
        && matches!(
            planet_gen::biome_at(cfg, centre, h),
            Biome::Fields | Biome::Jungle
        )
        && crate::ruins::flat(cfg, centre, 40.0, 16.0);
    cache.write().expect("farm cache").insert(key, v);
    v
}

/// The way a piece's +x faces on the ground at `up`: `yaw` turned from
/// east toward north, in the tangent plane. The rule every turn [`lay`]
/// gives is read by.
pub fn facing(up: Vec3, yaw: f32) -> Vec3 {
    let (north, east) = crate::geo::north_east(up);
    (east * yaw.cos() + north * yaw.sin()).normalize()
}

/// A direction's latitude and longitude, degrees: what a log names a farm
/// by, for `--at`.
pub fn degrees(d: Vec3) -> (f32, f32) {
    let at = crate::geo::lat_lon(d);
    (at.lat.to_degrees(), at.lon.to_degrees())
}

/// A point `offset` metres (east, north) from `direction` in its tangent
/// plane, on a body `radius_m` round.
pub fn offset(direction: Vec3, offset: Vec2, radius_m: f32) -> Vec3 {
    let (north, east) = crate::geo::north_east(direction);
    (direction * radius_m + east * offset.x + north * offset.y).normalize()
}

impl Farms {
    /// Half the farm's plan across and along, metres.
    pub fn half(&self) -> Vec2 {
        Vec2::new(
            self.cols as f32 * (self.plot_m.0 + self.lane_m),
            self.rows as f32 * (self.plot_m.1 + self.lane_m),
        ) * 0.5
    }

    /// The farm of grid cell `c`, if it has one, before its ground is asked.
    fn candidate(&self, cfg: &TerrainConfig, c: IVec3) -> Option<Farm> {
        let seed = cell_word(world_word(cfg), c);
        if roll(seed, 1) >= self.chance {
            return None;
        }
        let p = Vec3::new(
            c.x as f32 + 0.3 + 0.4 * roll(seed, 2),
            c.y as f32 + 0.3 + 0.4 * roll(seed, 3),
            c.z as f32 + 0.3 + 0.4 * roll(seed, 4),
        );
        // The cell's point must lie near the sphere's shell, so each farm is
        // one cell's and the scatter is even over the sphere.
        let r = cfg.radius_m / self.spacing_m;
        if (p.length() - r).abs() > 0.5 {
            return None;
        }
        Some(Farm {
            centre: p.normalize(),
            turn: roll(seed, 5) * std::f32::consts::TAU,
            seed,
            cell: c,
        })
    }

    /// The farm of grid cell `c`, if it has one on dry grassland.
    pub fn farm(&self, cfg: &TerrainConfig, c: IVec3) -> Option<Farm> {
        self.candidate(cfg, c)
            .filter(|f| grassland(cfg, c, f.centre))
    }

    /// Every farm of the world.
    pub fn all(&self, cfg: &TerrainConfig) -> Vec<Farm> {
        let n = (cfg.radius_m / self.spacing_m).ceil() as i32 + 1;
        let mut out = Vec::new();
        for x in -n..=n {
            for y in -n..=n {
                for z in -n..=n {
                    if let Some(f) = self.farm(cfg, IVec3::new(x, y, z)) {
                        out.push(f);
                    }
                }
            }
        }
        out
    }

    /// The point `d` in `farm`'s own plane, metres.
    pub fn local(&self, farm: &Farm, d: Vec3, radius_m: f32) -> Vec2 {
        let (north, east) = crate::geo::north_east(farm.centre);
        let v = (d.normalize_or(farm.centre) - farm.centre) * radius_m;
        let flat = Vec2::new(v.dot(east), v.dot(north));
        Vec2::from_angle(-farm.turn).rotate(flat)
    }

    /// The direction of the point `local` of `farm`'s plane.
    pub fn direction(&self, farm: &Farm, local: Vec2, radius_m: f32) -> Vec3 {
        offset(
            farm.centre,
            Vec2::from_angle(farm.turn).rotate(local),
            radius_m,
        )
    }

    /// A plot's kind, from its farm's seed.
    pub fn kind(&self, farm: &Farm, col: u32, row: u32) -> PlotKind {
        let (mc, mr) = (self.cols / 2, self.rows / 2);
        if (mc.saturating_sub(1)..=mc).contains(&col) && (mr.saturating_sub(1)..=mr).contains(&row)
        {
            return PlotKind::Yard;
        }
        let s = hash(farm.seed ^ (col * 31 + row + 7).wrapping_mul(0x2545_f491));
        let r = roll(s, 1);
        if r < self.field_share {
            PlotKind::Field {
                crop: hash(s ^ 0x5eed),
            }
        } else if r < self.field_share + self.orchard_share {
            PlotKind::Orchard
        } else if r < self.field_share + self.orchard_share + self.solar_share {
            PlotKind::Solar
        } else {
            PlotKind::Wild
        }
    }

    /// The middle of plot (`col`, `row`) in the farm's plane, metres.
    pub fn plot_middle(&self, col: u32, row: u32) -> Vec2 {
        let step = Vec2::new(self.plot_m.0 + self.lane_m, self.plot_m.1 + self.lane_m);
        Vec2::new(col as f32 + 0.5, row as f32 + 0.5) * step - self.half()
    }

    /// The plot a point of a farm's plane is in, off its lanes.
    pub fn plot_of(&self, local: Vec2) -> Option<(u32, u32)> {
        let step = Vec2::new(self.plot_m.0 + self.lane_m, self.plot_m.1 + self.lane_m);
        let p = (local + self.half()) / step;
        if p.x < 0.0 || p.y < 0.0 || p.x >= self.cols as f32 || p.y >= self.rows as f32 {
            return None;
        }
        let into = (p - p.floor()) * step;
        let lane = self.lane_m * 0.5;
        if into.x < lane || into.y < lane || step.x - into.x < lane || step.y - into.y < lane {
            return None;
        }
        Some((p.x as u32, p.y as u32))
    }

    /// Whether `d` is inside a farm's plan, its lanes and yard included: no
    /// wild tree stands there (the app's cleared bit), so its yard, orchards
    /// and solar fields are open ground.
    pub fn within(&self, cfg: &TerrainConfig, d: Vec3) -> bool {
        let p = d.normalize_or(Vec3::Y) * (cfg.radius_m / self.spacing_m);
        let c = p.floor().as_ivec3();
        // Its plots and a margin round them, where its aqueduct runs.
        let half = self.half() + Vec2::splat(MARGIN_M);
        let reach = half.length() / cfg.radius_m;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let cell = c + IVec3::new(dx, dy, dz);
                    let Some(farm) = self.candidate(cfg, cell) else {
                        continue;
                    };
                    if (d.normalize_or(Vec3::Y) - farm.centre).length() > reach * 1.05 {
                        continue;
                    }
                    let local = self.local(&farm, d, cfg.radius_m);
                    if local.x.abs() <= half.x
                        && local.y.abs() <= half.y
                        && grassland(cfg, cell, farm.centre)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Which farm and plot `d` is in, if any.
    pub fn plot_at(&self, cfg: &TerrainConfig, d: Vec3) -> Option<PlotAt> {
        let p = d.normalize_or(Vec3::Y) * (cfg.radius_m / self.spacing_m);
        let c = p.floor().as_ivec3();
        let reach = self.half().length() / cfg.radius_m;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let cell = c + IVec3::new(dx, dy, dz);
                    let Some(farm) = self.candidate(cfg, cell) else {
                        continue;
                    };
                    // The chord first: most cells are far from any farm.
                    if (d.normalize_or(Vec3::Y) - farm.centre).length() > reach * 1.05 {
                        continue;
                    }
                    let local = self.local(&farm, d, cfg.radius_m);
                    let Some((col, row)) = self.plot_of(local) else {
                        continue;
                    };
                    if !grassland(cfg, cell, farm.centre) {
                        continue;
                    }
                    return Some(PlotAt {
                        farm,
                        col,
                        row,
                        kind: self.kind(&farm, col, row),
                        local,
                    });
                }
            }
        }
        None
    }

    /// Whether `d`'s grass is a farm's field.
    pub fn tilled(&self, cfg: &TerrainConfig, d: Vec3) -> bool {
        self.plot_at(cfg, d)
            .is_some_and(|p| matches!(p.kind, PlotKind::Field { .. }))
    }
}

/// `assets/config/solaria_towns.ron`: which worlds have farms drawn, and what
/// stands on them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FarmsData {
    /// The generator ids whose farms are drawn (each must carry `farms`).
    pub generators: Vec<u32>,
    /// The game's crops a field may be, by code.
    pub crops: Vec<String>,
    /// The share of fields ripe (the rest a stage short of it).
    pub ripe_share: f32,
    /// Houses a yard, the least and the most; the presets and kits they are.
    pub houses: (u32, u32),
    pub presets: Vec<String>,
    pub kits: Vec<String>,
    /// Tall windmills a farm, the least and the most.
    pub windmills: (u32, u32),
    /// The chance a yard has a glass dome over an orchard, and its trees.
    pub dome: f32,
    pub dome_trees: (u32, u32),
    /// The orchards' rows and trees apart, metres.
    pub orchard_m: (f32, f32),
    /// The solar arrays' rows and arrays apart, metres.
    pub solar_m: (f32, f32),
    /// An aqueduct crosses ground that falls at least this far below its
    /// deck, metres; its bays are this long.
    pub aqueduct_dip_m: f32,
    pub aqueduct_bay_m: f32,
    /// The monorail's ring round the yard, metres, and its pylons.
    pub monorail_m: f32,
    pub monorail_pylons: u32,
    /// The mill's chance where a river runs through a farm.
    pub water_mill: f32,
    /// A farm is drawn within this far of the eye, metres.
    pub shown_m: f32,
}

impl FarmsData {
    pub fn shipped() -> Self {
        ron::from_str(include_str!("../../../assets/config/solaria_towns.ron"))
            .expect("solaria_towns.ron parses")
    }

    /// Whether a generator's farms are drawn.
    pub fn on(&self, generator: u32) -> bool {
        self.generators.contains(&generator)
    }

    /// Every generator a world with farms, every range in order, every
    /// crop, preset and share real.
    pub fn validate(&self, presets: &crate::building::presets::Presets) -> Result<(), String> {
        for g in &self.generators {
            let cfg = TerrainConfig::for_generator(*g).ok_or(format!("no generator {g}"))?;
            if cfg.farms.is_none() {
                return Err(format!("generator {g} has no farms"));
            }
        }
        for (name, (lo, hi)) in [
            ("houses", self.houses),
            ("windmills", self.windmills),
            ("dome_trees", self.dome_trees),
        ] {
            if lo > hi {
                return Err(format!("{name}: {lo} is over {hi}"));
            }
        }
        for (name, v) in [
            ("ripe_share", self.ripe_share),
            ("dome", self.dome),
            ("water_mill", self.water_mill),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return Err(format!("{name} {v} is not a share"));
            }
        }
        if self.crops.is_empty() || self.presets.is_empty() || self.kits.is_empty() {
            return Err("a farm needs a crop, a preset and a kit".into());
        }
        if let Some(c) = self
            .crops
            .iter()
            .find(|c| crate::farming::Crop::by_code(c).is_none())
        {
            return Err(format!("no crop {c}"));
        }
        if let Some(p) = self.presets.iter().find(|p| presets.get(p).is_none()) {
            return Err(format!("no preset {p}"));
        }
        for (name, (a, b)) in [("orchard_m", self.orchard_m), ("solar_m", self.solar_m)] {
            if a < 1.0 || b < 1.0 {
                return Err(format!("{name} under a metre"));
            }
        }
        if self.monorail_pylons < 3 || self.aqueduct_bay_m <= 0.0 {
            return Err("a monorail needs three pylons and an aqueduct its bays".into());
        }
        Ok(())
    }

    /// The crop a field's roll names.
    pub fn crop(&self, roll: u32) -> &str {
        &self.crops[roll as usize % self.crops.len()]
    }
}

/// What a piece of a farm is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// One of the planner's presets, whole, in a kit.
    House { preset: String, kit: String },
    /// A tall windmill.
    Windmill,
    /// The game's water mill, on a river's bank.
    WaterMill,
    /// A solar array.
    Solar,
    /// An orchard tree; `domed` under the glass.
    Tree,
    /// The terraced garden tower.
    Tower,
    /// The glass dome.
    Dome,
    /// A monorail pylon; the beam runs on to the next pylon of the ring.
    Pylon { next: usize },
    /// An aqueduct bay, its deck `deck_m` over the sea level.
    Aqueduct { deck_m: f32 },
    /// A field: plot (`col`, `row`) in the crop named, ripe or not.
    Field {
        col: u32,
        row: u32,
        crop: String,
        ripe: bool,
    },
}

/// A piece of a farm: what, where it stands (a unit direction), its turn
/// about its up from north, its own seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub direction: Vec3,
    pub yaw: f32,
    pub seed: u32,
}

fn count((lo, hi): (u32, u32), r: f32) -> u32 {
    (lo + (r * (hi - lo + 1) as f32) as u32).min(hi)
}

/// A farm's pieces, laid from its seed.
pub fn lay(farm: &Farm, farms: &Farms, cfg: &TerrainConfig, data: &FarmsData) -> Vec<Item> {
    let radius = cfg.radius_m;
    let mut k = 200u32;
    let mut next = || {
        k += 1;
        roll(farm.seed, k)
    };
    let mut items: Vec<Item> = Vec::new();
    let mut taken: Vec<(Vec2, f32)> = Vec::new();
    let at = |local: Vec2| farms.direction(farm, local, radius);
    let push = |items: &mut Vec<Item>, kind: Kind, local: Vec2, yaw: f32| {
        let seed = hash(farm.seed ^ (items.len() as u32 + 1).wrapping_mul(0x9e37_79b9));
        items.push(Item {
            kind,
            direction: farms.direction(farm, local, radius),
            yaw,
            seed,
        });
    };
    let turn = farm.turn;
    // The plots: fields, orchards and solar fields.
    let mut orchards = Vec::new();
    for col in 0..farms.cols {
        for row in 0..farms.rows {
            let mid = farms.plot_middle(col, row);
            match farms.kind(farm, col, row) {
                PlotKind::Field { crop } => {
                    let ripe = roll(farm.seed ^ crop, 3) < data.ripe_share;
                    push(
                        &mut items,
                        Kind::Field {
                            col,
                            row,
                            crop: data.crop(crop).to_string(),
                            ripe,
                        },
                        mid,
                        turn,
                    );
                }
                PlotKind::Orchard => orchards.push(mid),
                PlotKind::Solar => {
                    let (rows_m, along_m) = data.solar_m;
                    let (w, d) = (farms.plot_m.0 * 0.5 - 2.5, farms.plot_m.1 * 0.5 - 2.0);
                    let mut y = -d;
                    while y <= d {
                        let mut x = -w;
                        while x <= w {
                            let p = mid + Vec2::new(x, y);
                            if crate::ruins::flat(cfg, at(p), 2.0, 1.5) {
                                push(&mut items, Kind::Solar, p, turn);
                            }
                            x += along_m;
                        }
                        y += rows_m;
                    }
                }
                PlotKind::Yard | PlotKind::Wild => {}
            }
        }
    }
    for mid in orchards {
        let (rows_m, along_m) = data.orchard_m;
        let (w, d) = (farms.plot_m.0 * 0.5 - 2.0, farms.plot_m.1 * 0.5 - 2.0);
        let mut y = -d;
        while y <= d {
            let mut x = -w;
            while x <= w {
                let p = mid + Vec2::new(x, y);
                if planet_gen::surface_altitude(cfg, at(p)) > cfg.sea_level_m + 1.0
                    && !planet_gen::in_river(cfg, at(p))
                {
                    push(&mut items, Kind::Tree, p, next() * std::f32::consts::TAU);
                }
                x += along_m;
            }
            y += rows_m;
        }
    }
    let step = Vec2::new(farms.plot_m.0 + farms.lane_m, farms.plot_m.1 + farms.lane_m);
    let h = farms.half();
    // An aqueduct across a valley: down the inner lane on one of the
    // yard's four sides or along one of the farm's edges, its deck level
    // with the lower of the ground at its two ends, built only where the
    // ground between falls below that (a real crossing, its ends on the
    // ground). The line with the deepest valley is taken.
    let bay_m = data.aqueduct_bay_m;
    // (its valley's depth, its deck, its bays and their ground, its turn)
    type Line = (f32, f32, Vec<(Vec2, f32)>, f32);
    let mut best: Option<Line> = None;
    for (along_x, offset) in [
        (true, h.y - step.y),
        (true, -(h.y - step.y)),
        (false, h.x - step.x),
        (false, -(h.x - step.x)),
        (true, h.y + 3.0),
        (true, -(h.y + 3.0)),
        (false, h.x + 3.0),
        (false, -(h.x + 3.0)),
    ] {
        let length = if along_x { 2.0 * h.x } else { 2.0 * h.y };
        let bays = (length / bay_m) as i32;
        let point = |i: i32| {
            let s = -length * 0.5 + (i as f32 + 0.5) * bay_m;
            if along_x {
                Vec2::new(s, offset)
            } else {
                Vec2::new(offset, s)
            }
        };
        let line: Vec<(Vec2, f32)> = (0..bays)
            .map(|i| (point(i), crate::column::surface_m(cfg, at(point(i)))))
            .collect();
        let (Some(a), Some(b)) = (line.first(), line.last()) else {
            continue;
        };
        let deck = a.1.min(b.1);
        let lowest = line.iter().map(|l| l.1).fold(f32::MAX, f32::min);
        let wet = line.iter().any(|l| planet_gen::in_river(cfg, at(l.0)));
        let dip = deck - lowest;
        if dip >= data.aqueduct_dip_m
            && lowest > cfg.sea_level_m - 2.0
            && !wet
            && best.as_ref().is_none_or(|b| dip > b.0)
        {
            let yaw = if along_x {
                turn
            } else {
                turn + std::f32::consts::FRAC_PI_2
            };
            best = Some((dip, deck, line, yaw));
        }
    }
    let mut arcade: Vec<Vec2> = Vec::new();
    if let Some((_, deck, line, yaw)) = best {
        for (p, g) in line {
            if deck - g > 0.8 {
                push(&mut items, Kind::Aqueduct { deck_m: deck }, p, yaw);
                arcade.push(p);
            }
        }
    }
    let near_arcade = |p: Vec2, m: f32| arcade.iter().any(|q| q.distance(p) < m + 3.0);
    // The yard: the tower, the dome over its trees, the houses.
    let yard = step * 0.72;
    let mut place = |items: &mut Vec<Item>,
                     next: &mut dyn FnMut() -> f32,
                     kind: Kind,
                     clear: f32,
                     rise: f32|
     -> Option<Vec2> {
        for _ in 0..12 {
            let p = Vec2::new((next() - 0.5) * 2.0 * yard.x, (next() - 0.5) * 2.0 * yard.y);
            if taken.iter().any(|(q, c)| q.distance(p) < clear + c) || near_arcade(p, clear) {
                continue;
            }
            if !crate::ruins::flat(cfg, at(p), clear.max(1.0), rise)
                || planet_gen::in_river(cfg, at(p))
            {
                continue;
            }
            taken.push((p, clear));
            let yaw = (next() * 6.0).floor() * std::f32::consts::FRAC_PI_3 + turn;
            push(items, kind, p, yaw);
            return Some(p);
        }
        None
    };
    place(&mut items, &mut next, Kind::Tower, 6.0, 3.0);
    if next() < data.dome
        && let Some(p) = place(&mut items, &mut next, Kind::Dome, 10.0, 2.0)
    {
        for i in 0..count(data.dome_trees, next()) {
            let a = i as f32 * 2.1 + next();
            let q = p + Vec2::new(a.cos(), a.sin()) * 3.2;
            push(&mut items, Kind::Tree, q, next() * std::f32::consts::TAU);
        }
    }
    for _ in 0..count(data.houses, next()) {
        let preset = data.presets
            [(next() * data.presets.len() as f32) as usize % data.presets.len()]
        .clone();
        let kit = data.kits[(next() * data.kits.len() as f32) as usize % data.kits.len()].clone();
        place(&mut items, &mut next, Kind::House { preset, kit }, 7.0, 2.5);
    }
    // Tall windmills where the lanes cross, out of the yard and clear of
    // the arcade.
    let mut crossings = Vec::new();
    for c in 0..=farms.cols {
        for r in 0..=farms.rows {
            let p = Vec2::new(c as f32, r as f32) * step - h;
            if p.length() > yard.length() + 6.0 && !near_arcade(p, 2.5) {
                crossings.push(p);
            }
        }
    }
    for _ in 0..count(data.windmills, next()) {
        if crossings.is_empty() {
            break;
        }
        let i = (next() * crossings.len() as f32) as usize % crossings.len();
        let p = crossings.swap_remove(i);
        if crate::ruins::flat(cfg, at(p), 2.5, 2.0) {
            push(
                &mut items,
                Kind::Windmill,
                p,
                next() * std::f32::consts::TAU,
            );
        }
    }
    // A water mill on the bank of a river that runs through the farm: its
    // house on the first dry ground across the flow from the water, its
    // wheel (along +x) toward the water.
    if next() < data.water_mill {
        let dry = |q: Vec3| {
            crate::rivers::water(cfg, q).is_empty()
                && !planet_gen::in_river(cfg, q)
                && crate::column::surface_m(cfg, q) > cfg.sea_level_m
        };
        'search: for j in 0..24 {
            for i in 0..24 {
                let p = Vec2::new(
                    -h.x + (i as f32 + 0.5) * 2.0 * h.x / 24.0,
                    -h.y + (j as f32 + 0.5) * 2.0 * h.y / 24.0,
                );
                let d = at(p);
                let Some(river) = crate::rivers::at(cfg, d) else {
                    continue;
                };
                if river.half_width_m < 1.5 || dry(d) {
                    continue;
                }
                let across = river.upstream.cross(d).normalize_or_zero();
                let bank = [across, -across].into_iter().find_map(|side| {
                    (1..30)
                        .map(|s| (side, (d * radius + side * s as f32).normalize()))
                        .find(|(_, q)| dry(*q))
                });
                let Some((side, edge)) = bank else {
                    continue;
                };
                let house = (edge * radius + side * 0.9).normalize();
                let (north, east) = crate::geo::north_east(house);
                let yaw = (-side).dot(north).atan2((-side).dot(east));
                items.push(Item {
                    kind: Kind::WaterMill,
                    direction: house,
                    yaw,
                    seed: hash(farm.seed ^ 0x3311),
                });
                break 'search;
            }
        }
    }
    // The monorail's ring round the yard, each pylon's beam to the next one
    // standing (none in the arcade's way).
    let n = data.monorail_pylons as usize;
    let ring: Vec<(Vec2, f32)> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            (Vec2::new(a.cos(), a.sin()) * data.monorail_m, a)
        })
        .filter(|(p, _)| !near_arcade(*p, 1.0))
        .collect();
    let first = items.len();
    for (k, (p, a)) in ring.iter().enumerate() {
        push(
            &mut items,
            Kind::Pylon {
                next: first + (k + 1) % ring.len(),
            },
            *p,
            turn + a + std::f32::consts::FRAC_PI_2,
        );
    }
    items
}

#[cfg(test)]
mod tests;
