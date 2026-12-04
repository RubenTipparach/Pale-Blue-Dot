//! An ecumenopolis: a world built over from coast to coast (`intro-cutscene`
//! design 23y, "Metropoline the ecumenopolis"). Every dry top is paved by
//! the generator ([`crate::planet_gen::top_material`]) and every lot of the
//! grid carries a building, laid here from the world's seed and the lot's
//! address. Derived, never saved: the same seed lays the same city.
//!
//! A lot is a lattice point [`Ecumenopolis::lot_levels`] levels over the
//! finest, so its neighbours are `2^lot_levels` fine cells away along the
//! fine grid's own axes, and a building covers the cluster of fine cells
//! within `k` steps of its lot: its walls follow that cluster's zigzag.

use crate::cell_key::Address;
use crate::planet_gen::TerrainConfig;
use glam::Vec3;

/// A world built over (generator data: a change to it is a new generator).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ecumenopolis {
    /// Lots are lattice points this many levels over the finest: 3 puts
    /// them 8 fine cells apart.
    pub lot_levels: u8,
    /// A lot that is also a point this many levels over the lots' may be a
    /// spire's, at `spire_chance`; its six neighbouring lots are its plaza.
    pub spire_levels: u8,
    pub spire_chance: f32,
    /// The district field's size, m: where the towers crowd.
    pub district_m: f32,
    /// The tallness a lot needs for a mixed block, and for the towers.
    pub mixed_above: f32,
    pub towers_above: f32,
    /// The share of lots with a street lamp on their plaza.
    pub lamp_chance: f32,
    /// The share of neighbouring tower pairs joined by a skyway, and the
    /// least height both must have, m.
    pub skyway_chance: f32,
    pub skyway_min_m: f32,
    /// The deepest drop under a building's highest corner its plinth
    /// reaches, m: a lot on steeper ground is left as paving.
    pub plinth_m: f32,
}

impl Ecumenopolis {
    /// Metropoline's (design 23y, after M41's METROPOLINE tab).
    pub const METROPOLINE: Self = Self {
        lot_levels: 3,
        spire_levels: 3,
        spire_chance: 0.3,
        district_m: 700.0,
        mixed_above: 0.42,
        towers_above: 0.68,
        lamp_chance: 0.45,
        skyway_chance: 0.35,
        skyway_min_m: 60.0,
        plinth_m: 24.0,
    };

    /// How many fine cells apart two neighbouring lots are.
    pub fn lot_cells(&self) -> u32 {
        1 << self.lot_levels
    }
}

/// What a building is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hab,
    Tower,
    Spire,
}

/// One baked building (`tools/art/metropoline_props.py` bakes each, with its
/// parts named `<name>_<texture>`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prototype {
    pub name: &'static str,
    pub kind: Kind,
    /// Its cluster: the fine cells within `k` steps of its lot.
    pub k: u8,
    /// Its roof's height over its foot, m (a spire's needle goes higher).
    pub height_m: f32,
}

/// The baked buildings, hab blocks first, then towers by height, then the
/// spires. Every height a whole number of 3 m storeys.
pub const PROTOTYPES: [Prototype; 10] = [
    proto("hab_k2_24", Kind::Hab, 2, 24.0),
    proto("hab_k3_36", Kind::Hab, 3, 36.0),
    proto("hab_k2_48", Kind::Hab, 2, 48.0),
    proto("hab_k3_60", Kind::Hab, 3, 60.0),
    proto("tower_k3_72", Kind::Tower, 3, 72.0),
    proto("tower_k3_111", Kind::Tower, 3, 111.0),
    proto("tower_k3_150", Kind::Tower, 3, 150.0),
    proto("tower_k3_186", Kind::Tower, 3, 186.0),
    proto("spire_k4_204", Kind::Spire, 4, 204.0),
    proto("spire_k5_282", Kind::Spire, 5, 282.0),
];

const fn proto(name: &'static str, kind: Kind, k: u8, height_m: f32) -> Prototype {
    Prototype {
        name,
        kind,
        k,
        height_m,
    }
}

const DISTRICT_SALT: u64 = 0xd157_1c75;

/// A lot's roll: the world's seed and its canonical address, mixed.
fn roll(seed: u64, a: Address, salt: u64) -> u64 {
    let mut x = seed
        ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ ((a.face as u64) << 56)
        ^ ((a.level as u64) << 48)
        ^ ((a.i as u64) << 24)
        ^ a.j as u64;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn unit(x: u64) -> f32 {
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Whether a direction is dry ground a lot may stand on: over the sea and
/// where no river's water stands.
pub fn dry(cfg: &TerrainConfig, direction: Vec3) -> bool {
    crate::planet_gen::surface_altitude(cfg, direction) >= cfg.sea_level_m
        && !crate::rivers::floods(cfg, direction)
}

/// The ground a building stands on at a direction, m over the radius.
pub fn ground_m(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    crate::column::natural_surface_m(cfg, direction)
}

/// The spire a lot carries, if it is one: a lot that is also a point
/// `spire_levels` over the lots' (its address a multiple of that step),
/// by chance. `a` is the lot's canonical address.
pub fn spire(eco: &Ecumenopolis, seed: u64, a: Address) -> Option<usize> {
    let step = 1u32 << eco.spire_levels;
    if !a.i.is_multiple_of(step) || !a.j.is_multiple_of(step) {
        return None;
    }
    let r = roll(seed, a, 1);
    if unit(r) >= eco.spire_chance {
        return None;
    }
    Some(if r & 1 == 0 { 8 } else { 9 })
}

/// The building an ordinary lot carries, by the district field and its
/// roll: hab blocks where the district is low, towers where it crowds.
pub fn pick(eco: &Ecumenopolis, cfg: &TerrainConfig, a: Address, direction: Vec3) -> usize {
    let district = crate::planet_gen::noise01(
        cfg.seed ^ DISTRICT_SALT,
        direction,
        cfg.scale_of(eco.district_m),
        3,
    );
    // The field's fBm sits about the middle; stretched so its cores reach
    // the towers and its edges the low blocks.
    let district = ((district - 0.5) * 2.2 + 0.5).clamp(0.0, 1.0);
    let r = roll(seed_of(cfg), a, 2);
    let (p, q) = (unit(r), unit(r.rotate_left(24)));
    let tall = district * (0.35 + 0.9 * q);
    let i = if tall < eco.mixed_above {
        (p * 4.0) as usize
    } else if tall < eco.towers_above {
        if p < 0.45 { 3 } else { 4 + (p * 2.0) as usize }
    } else if p < 0.3 {
        4
    } else {
        4 + ((p - 0.3) / 0.7 * 4.0) as usize
    };
    i.min(7)
}

/// The tallest ordinary building (not a spire) any lot at a direction may
/// carry, m: [`pick`]'s bound from the district field alone, with its roll
/// at its tallest. What the traffic's lanes keep over (`intro-cutscene`
/// design 29).
pub fn tallest_m(eco: &Ecumenopolis, cfg: &TerrainConfig, direction: Vec3) -> f32 {
    let district = crate::planet_gen::noise01(
        cfg.seed ^ DISTRICT_SALT,
        direction,
        cfg.scale_of(eco.district_m),
        3,
    );
    let district = ((district - 0.5) * 2.2 + 0.5).clamp(0.0, 1.0);
    let tall = district * (0.35 + 0.9);
    let i = if tall < eco.mixed_above {
        3
    } else if tall < eco.towers_above {
        5
    } else {
        7
    };
    PROTOTYPES[i].height_m
}

fn seed_of(cfg: &TerrainConfig) -> u64 {
    cfg.seed
}

/// A building's turn about its lot, sixths of a turn (its cluster is the
/// same at each; its fins and windows fall differently).
pub fn turn(seed: u64, a: Address) -> u8 {
    (roll(seed, a, 3) % 6) as u8
}

/// Whether a lot's plaza (the triangle toward its first two neighbours)
/// has a street lamp.
pub fn lamp(eco: &Ecumenopolis, seed: u64, a: Address) -> bool {
    unit(roll(seed, a, 4)) < eco.lamp_chance
}

/// A skyway between two neighbouring lots' buildings of `low_m` and
/// `high_m`: its height as a share of the lower, or none. The same for the
/// pair whichever is asked first.
pub fn skyway(eco: &Ecumenopolis, seed: u64, a: Address, b: Address, low_m: f32) -> Option<f32> {
    if low_m < eco.skyway_min_m {
        return None;
    }
    let (x, y) = if (a.face, a.i, a.j) <= (b.face, b.i, b.j) {
        (a, b)
    } else {
        (b, a)
    };
    let r = roll(seed, x, 5) ^ roll(seed, y, 6);
    (unit(r) < eco.skyway_chance).then(|| 0.3 + 0.4 * unit(r.rotate_left(20)))
}

/// One lot as the grid gives it: its canonical address, its centre, and
/// its neighbouring lots (indices into the same slice, `None` where one is
/// not in it) with their directions.
#[derive(Clone, Debug)]
pub struct LotIn {
    pub address: Address,
    pub direction: Vec3,
    pub neighbours: Vec<(Option<usize>, Vec3)>,
}

/// A building laid on a lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Building {
    pub lot: usize,
    /// Its lot's centre, a unit direction.
    pub direction: Vec3,
    pub proto: usize,
    /// Its foot, m over the radius: its cluster's highest corner.
    pub base_m: f32,
    /// How far its plinth must reach under its foot, m.
    pub drop_m: f32,
    /// The direction to its lot's first neighbour, in its tangent plane:
    /// the fine grid's axis its cluster is laid along, turned by its turn.
    pub axis: Vec3,
    /// The local fine cell's width, m (the sphere's spread about 2.833).
    pub cell_m: f32,
}

/// A street lamp, at a plaza's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub direction: Vec3,
    pub base_m: f32,
}

/// A skyway from one building's wall to the next's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skyway {
    pub from: Building,
    pub to: Building,
    /// Its deck, m over the radius.
    pub height_m: f32,
}

/// What floats on a sea lot (`intro-cutscene` design 52): a boat, its
/// heading along the sea, or a channel buoy by the shore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CraftKind {
    /// One of [`BOATS`].
    Boat(usize),
    /// One of [`BUOYS`].
    Buoy(usize),
}

/// The baked boats (`tools/art/metropoline_boats.py`), by name.
pub const BOATS: [&str; 3] = ["boat_ferry", "boat_work", "boat_cruiser"];
/// The baked buoys, by their lamp: red, green, yellow.
pub const BUOYS: [&str; 3] = ["buoy_red", "buoy_green", "buoy_yellow"];

/// A boat or a buoy on the sea, at the sea's level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Craft {
    /// Its lot's centre, a unit direction.
    pub direction: Vec3,
    pub kind: CraftKind,
    /// Its bow's way, in its tangent plane.
    pub heading: Vec3,
}

/// The depth of sea a boat needs under it, m.
pub const BOAT_DEPTH_M: f32 = 4.0;
/// The depth a buoy needs, m (no buoy on a beach's wet sand).
pub const BUOY_DEPTH_M: f32 = 1.0;
/// The share of open-sea lots with a boat, and of shore lots with a buoy.
pub const BOAT_CHANCE: f32 = 1.0 / 90.0;
pub const BUOY_CHANCE: f32 = 1.0 / 6.0;

/// What a sea lot carries, if anything: a boat on open sea at least
/// [`BOAT_DEPTH_M`] deep with no shore among its neighbours, a buoy on a
/// lot with dry land among them. Never on a river or a canal (their water
/// stands over the sea's level), never on dry ground. `neighbours` are the
/// lot's neighbouring lots' directions.
pub fn craft(
    cfg: &TerrainConfig,
    seed: u64,
    a: Address,
    up: Vec3,
    neighbours: &[Vec3],
) -> Option<Craft> {
    let depth = cfg.sea_level_m - crate::planet_gen::surface_altitude(cfg, up);
    if depth < BUOY_DEPTH_M {
        return None;
    }
    let shore = neighbours.iter().any(|n| dry(cfg, *n));
    let r = roll(seed, a, 7);
    let kind = if shore {
        (unit(r) < BUOY_CHANCE).then_some(CraftKind::Buoy((r >> 8) as usize % BUOYS.len()))?
    } else if depth >= BOAT_DEPTH_M {
        (unit(r) < BOAT_CHANCE).then_some(CraftKind::Boat((r >> 8) as usize % BOATS.len()))?
    } else {
        return None;
    };
    let first = neighbours.first().map_or(Vec3::X, |n| tangent(up, *n));
    let turn = unit(roll(seed, a, 8)) * std::f32::consts::TAU;
    Some(Craft {
        direction: up,
        kind,
        heading: glam::Quat::from_axis_angle(up, turn) * first,
    })
}

/// What a set of lots carries.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub buildings: Vec<Building>,
    pub lamps: Vec<Lamp>,
    pub skyways: Vec<Skyway>,
    /// Boats and buoys on its sea lots (design 52).
    pub craft: Vec<Craft>,
}

fn tangent(up: Vec3, toward: Vec3) -> Vec3 {
    (toward - up * toward.dot(up)).normalize_or(Vec3::X)
}

fn slerp(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let angle = a.angle_between(b);
    if angle < 1e-7 {
        return a;
    }
    let s = angle.sin();
    (a * ((1.0 - t) * angle).sin() / s + b * (t * angle).sin() / s).normalize()
}

/// Lay the buildings, lamps and skyways of the lots `keep` says to keep,
/// reading the rest of `lots` for their neighbours (a spire's plaza, a
/// skyway's far end). Deterministic: in lot order.
pub fn lay(
    eco: &Ecumenopolis,
    cfg: &TerrainConfig,
    lots: &[LotIn],
    keep: impl Fn(usize) -> bool,
) -> Laid {
    let seed = cfg.seed;
    let spires: Vec<Option<usize>> = lots.iter().map(|l| spire(eco, seed, l.address)).collect();
    let lot_cells = eco.lot_cells() as f32;
    let mut out = Laid::default();
    // Every lot's building, kept or not, so a skyway knows its far end.
    let mut building: Vec<Option<Building>> = vec![None; lots.len()];
    let wanted: Vec<bool> = (0..lots.len())
        .map(|i| keep(i) || lots[i].neighbours.iter().any(|(n, _)| n.is_some_and(&keep)))
        .collect();
    for (i, lot) in lots.iter().enumerate() {
        if !wanted[i] || lot.neighbours.len() < 5 {
            continue;
        }
        let proto = match spires[i] {
            Some(p) => p,
            None => {
                // A spire's neighbours are its plaza.
                if lot
                    .neighbours
                    .iter()
                    .any(|(n, _)| n.is_some_and(|n| spires[n].is_some()))
                {
                    continue;
                }
                pick(eco, cfg, lot.address, lot.direction)
            }
        };
        let k = PROTOTYPES[proto].k as f32;
        let up = lot.direction;
        let mut high = f32::MIN;
        let mut low = f32::MAX;
        let mut wet = !dry(cfg, up);
        let mut width = 0.0;
        for (_, n) in &lot.neighbours {
            width += up.angle_between(*n) * cfg.radius_m / lot_cells;
            let corner = slerp(up, *n, k / lot_cells);
            wet |= !dry(cfg, corner);
            let g = ground_m(cfg, corner);
            high = high.max(g);
            low = low.min(g);
        }
        let g = ground_m(cfg, up);
        high = high.max(g);
        low = low.min(g);
        if wet || high - low > eco.plinth_m {
            continue;
        }
        let first = tangent(up, lot.neighbours[0].1);
        let t = turn(seed, lot.address) as f32 * std::f32::consts::FRAC_PI_3;
        let axis = glam::Quat::from_axis_angle(up, t) * first;
        building[i] = Some(Building {
            lot: i,
            direction: up,
            proto,
            base_m: high,
            drop_m: high - low,
            axis,
            cell_m: width / lot.neighbours.len() as f32,
        });
    }
    for (i, lot) in lots.iter().enumerate() {
        if !keep(i) {
            continue;
        }
        if let Some(b) = building[i] {
            out.buildings.push(b);
        } else if !dry(cfg, lot.direction) {
            let around: Vec<Vec3> = lot.neighbours.iter().map(|(_, n)| *n).collect();
            if let Some(c) = craft(cfg, seed, lot.address, lot.direction, &around) {
                out.craft.push(c);
            }
        }
        // The plaza between this lot and its first two neighbours.
        if lot.neighbours.len() >= 2 && lamp(eco, seed, lot.address) {
            let (a, b) = (lot.neighbours[0].1, lot.neighbours[1].1);
            let middle = (lot.direction + a + b).normalize();
            if dry(cfg, middle) {
                out.lamps.push(Lamp {
                    direction: middle,
                    base_m: ground_m(cfg, middle),
                });
            }
        }
        // Skyways to the neighbours later in the slice's order (each pair
        // once).
        let Some(here) = building[i] else {
            continue;
        };
        for (n, _) in &lot.neighbours {
            let Some(n) = *n else {
                continue;
            };
            let Some(there) = building[n] else {
                continue;
            };
            if lots[n].address == lot.address
                || (keep(n) && n < i)
                || PROTOTYPES[here.proto].kind == Kind::Hab
                || PROTOTYPES[there.proto].kind == Kind::Hab
            {
                continue;
            }
            // A pair split between two sets is laid by the set with the
            // lower address.
            if !keep(n)
                && (lots[n].address.face, lots[n].address.i, lots[n].address.j)
                    < (lot.address.face, lot.address.i, lot.address.j)
            {
                continue;
            }
            let low_m = PROTOTYPES[here.proto]
                .height_m
                .min(PROTOTYPES[there.proto].height_m);
            if let Some(share) = skyway(eco, seed, lot.address, lots[n].address, low_m) {
                out.skyways.push(Skyway {
                    from: here,
                    to: there,
                    height_m: here.base_m.max(there.base_m) + (low_m * share / 3.0).round() * 3.0,
                });
            }
        }
    }
    out
}

// ---- A district's light (design 52) ------------------------------------------
//
// One function says what colour and how bright a district's windows burn,
// wherever the city is drawn: the buildings' vertex colours in both tiers,
// the terrain's painted night field (`planet_surface.wgsl`'s
// `district_light`, the same integer hash and value noise ported line for
// line) and the far sphere's night map. Planet-frame metres on the sphere of
// the world's radius.

/// The districts' size, m: cells of a 3D grid, their borders warped.
pub const DISTRICT_LIGHT_M: f32 = 900.0;
/// The warp's scale and its reach, m.
const DISTRICT_WARP_M: f32 = 600.0;
const DISTRICT_WARP_REACH_M: f32 = 700.0;
/// The window palettes, as multipliers on the windows' own amber, and the
/// share of districts each takes (cumulative, of 1024).
pub const DISTRICT_PALETTE: [[f32; 3]; 5] = [
    [1.00, 1.00, 1.00],
    [1.20, 0.80, 0.55],
    [0.85, 1.05, 1.40],
    [0.50, 1.10, 1.90],
    [1.30, 0.65, 1.25],
];
pub const DISTRICT_SHARES: [u32; 5] = [307, 512, 737, 901, 1024];

/// The shader's `hash` (`planet_surface.wgsl`), integer for integer.
pub fn gpu_hash(x: u32) -> u32 {
    let mut h = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (h >> 22) ^ h
}

fn city_cell(c: [i32; 3], salt: u32) -> f32 {
    let h = gpu_hash(
        (c[0] as u32).wrapping_mul(0x8da6_b343)
            ^ (c[1] as u32).wrapping_mul(0xd816_3841)
            ^ (c[2] as u32).wrapping_mul(0xcb1a_b31f)
            ^ salt,
    );
    (h & 0xffff) as f32 / 65535.0
}

/// The shader's `city_noise`: a value noise on the unit grid, smoothstepped.
pub fn city_noise(p: Vec3, salt: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let w = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let i = [i.x as i32, i.y as i32, i.z as i32];
    let c = |x: i32, y: i32, z: i32| city_cell([i[0] + x, i[1] + y, i[2] + z], salt);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let a = mix(
        mix(c(0, 0, 0), c(1, 0, 0), w.x),
        mix(c(0, 1, 0), c(1, 1, 0), w.x),
        w.y,
    );
    let b = mix(
        mix(c(0, 0, 1), c(1, 0, 1), w.x),
        mix(c(0, 1, 1), c(1, 1, 1), w.x),
        w.y,
    );
    mix(a, b, w.z)
}

/// The painted field's district share at a place: how much of it is lit
/// (`city_night_field`'s own, 0..1).
pub fn district_share(p: Vec3) -> f32 {
    let d = 0.6 * city_noise(p / 900.0, 0x51) + 0.4 * city_noise(p / 170.0, 0x77);
    let t = ((d - 0.44) / (0.70 - 0.44)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which palette a district takes at a place (an index into
/// [`DISTRICT_PALETTE`]).
pub fn district_palette(p: Vec3) -> usize {
    let warp = Vec3::new(
        city_noise(p / DISTRICT_WARP_M, 0x91),
        city_noise(p / DISTRICT_WARP_M, 0x92),
        city_noise(p / DISTRICT_WARP_M, 0x93),
    ) - Vec3::splat(0.5);
    let q = ((p + warp * DISTRICT_WARP_REACH_M) / DISTRICT_LIGHT_M).floor();
    let h = gpu_hash(
        (q.x as i32 as u32).wrapping_mul(0x9e37_79b9)
            ^ (q.y as i32 as u32).wrapping_mul(0x85eb_ca6b)
            ^ (q.z as i32 as u32).wrapping_mul(0xc2b2_ae35)
            ^ 0xd1,
    ) & 1023;
    DISTRICT_SHARES.iter().position(|&s| h < s).unwrap_or(0)
}

/// How brightly a district burns, by its share: 0.6 to 1.4.
pub fn district_level(p: Vec3) -> f32 {
    0.6 + 0.8 * district_share(p)
}

/// A district's light at a place: its palette times its level, the
/// multiplier on its windows' glow. `p` is planet-frame metres on the
/// world's sphere (a direction times its radius).
pub fn district_light(p: Vec3) -> [f32; 3] {
    let k = district_level(p);
    DISTRICT_PALETTE[district_palette(p)].map(|c| c * k)
}

#[cfg(test)]
mod tests;
