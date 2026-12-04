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

/// What a set of lots carries.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub buildings: Vec<Building>,
    pub lamps: Vec<Lamp>,
    pub skyways: Vec<Skyway>,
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

#[cfg(test)]
mod tests;
