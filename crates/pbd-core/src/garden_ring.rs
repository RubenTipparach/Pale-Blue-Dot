//! Solaria's garden rings (`intro-cutscene` design 25 version 26, built in
//! design 26): twelve stations on edge round the garden world, each a wheel
//! whose deck is a band of a cylinder laid with the game's own cells.
//!
//! A cylinder is developable, so the game's flat offset hex grid wraps onto
//! the deck with no stretch: `cells_round` cells of exactly [`CELL_M`] round
//! the ring (its radius follows from them), rows [`row_m`] apart across it.
//! Every cell is a column on 1 m layers, laid by the mockup's rules (a water
//! channel, paths, raised beds, stone terraces up to the walls), kept as one
//! record a cell, and meshed here: hex prisms on the flat grid, carried onto
//! the cylinder vertex by vertex ([`Spec::warp`]).
//!
//! The hull, the glazing, the spokes and the hub span the whole structure
//! and are swept from the D-section, as a craft's hull is built (CLAUDE.md's
//! exception for craft and for what is built from cells).
//!
//! The station frame: +Y the ring's axis (across the deck), the deck's floor
//! at radius [`Spec::deck_radius_m`] about it; a deck point (x round the
//! ring, y up off the floor toward the hub, z across) goes to
//! `((R - y) cos t, z, (R - y) sin t)`, `t = x / R`.
//!
//! Spin and gravity are two settings, stylised on purpose (owner,
//! 2026-12-02: "24 mins then, it shoudld still be 1 g, we dont need super
//! accurate physics on these"): the wheel turns `spin_per_day` times a game
//! day off the world clock, and the deck pulls at `deck_gravity_g` toward
//! the floor whatever the spin.

use crate::daylight::DAY_S;
use glam::{DQuat, DVec3, Vec3};
use serde::Deserialize;
use std::f64::consts::{PI, TAU};

/// A cell's width across flats: the gold standard (CLAUDE.md, "Hex size is
/// fixed across every planet"), on the deck as on every world.
pub const CELL_M: f64 = 2.833;

/// The far mesh's sweep round the ring, steps.
pub const FAR_STEPS: u32 = 96;

/// One layer, as on the planet.
pub const LAYER_M: f64 = 1.0;

/// Earth's gravity, m/s^2: the deck's pull is a multiple of it.
pub const G_M_S2: f64 = 9.81;

/// The deck's columns stand on this, metres off the floor's datum.
pub const COLUMN_FOOT_M: f32 = -2.0;

/// A row's spacing across the deck: the offset grid's, `CELL_M * sqrt(3) / 2`.
pub fn row_m() -> f64 {
    CELL_M * 3f64.sqrt() / 2.0
}

/// A hex cell's circumradius (centre to corner).
fn corner_m() -> f64 {
    CELL_M / 3f64.sqrt()
}

/// The rings' settings (`assets/config/garden_rings.ron`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Spec {
    pub count: usize,
    pub orbit_m: f64,
    pub cells_round: u32,
    pub half_rows: i32,
    pub vault_m: f64,
    pub wall_m: f64,
    pub hull_m: f64,
    pub under_m: f64,
    pub spokes: u32,
    pub hoop_every: u32,
    /// Turns a game day.
    pub spin_per_day: f64,
    /// The deck's pull toward its floor, g.
    pub deck_gravity_g: f64,
    pub pass_m: f64,
    pub full_within_m: f64,
}

impl Spec {
    pub fn shipped() -> Self {
        let spec: Self = ron::from_str(include_str!("../../../assets/config/garden_rings.ron"))
            .expect("garden_rings.ron parses");
        spec.validate()
            .unwrap_or_else(|e| panic!("assets/config/garden_rings.ron: {e}"));
        spec
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.count == 0 || self.spokes < 3 || self.cells_round < 64 || self.half_rows < 3 {
            return Err("count, spokes, cells_round or half_rows too few".into());
        }
        if self.wall_m <= 0.0 || self.wall_m >= self.vault_m {
            return Err("wall_m must be inside the vault".into());
        }
        if !(self.spin_per_day > 0.0 && self.deck_gravity_g >= 0.0) {
            return Err("spin_per_day must be positive and deck_gravity_g not negative".into());
        }
        // the stations clear each other on their circle
        let apart = 2.0 * self.orbit_m * (PI / self.count as f64).sin();
        if apart < 2.0 * (self.deck_radius_m() + self.hull_m) {
            return Err(format!("stations {apart:.0} m apart overlap"));
        }
        Ok(())
    }

    /// The deck's radius about the axis: `cells_round` cells of [`CELL_M`]
    /// make its circumference.
    pub fn deck_radius_m(&self) -> f64 {
        f64::from(self.cells_round) * CELL_M / TAU
    }

    /// The deck's length round the ring.
    pub fn deck_length_m(&self) -> f64 {
        f64::from(self.cells_round) * CELL_M
    }

    /// Half the deck's width: the edge rows' far corners.
    pub fn half_width_m(&self) -> f64 {
        row_m() * f64::from(self.half_rows) + corner_m() / 2.0
    }

    /// Rows across the deck.
    pub fn rows(&self) -> u32 {
        (2 * self.half_rows + 1) as u32
    }

    /// One turn, s: half a game day at two turns a day.
    pub fn period_s(&self) -> f64 {
        f64::from(DAY_S) / self.spin_per_day
    }

    /// The wheel's turn about its axis at world time `seconds` (the clock's),
    /// radians in 0..2 pi; `phase` sets one station apart from the next.
    pub fn spin_angle(&self, seconds: f64, phase: f64) -> f64 {
        (TAU * (seconds / self.period_s()) + phase).rem_euclid(TAU)
    }

    /// The pull on something at `p` (station frame) on the deck: the
    /// configured g toward the floor, outward from the axis, whatever the
    /// spin. Zero on the axis.
    pub fn deck_gravity(&self, p: DVec3) -> DVec3 {
        let out = DVec3::new(p.x, 0.0, p.z);
        out.try_normalize()
            .map_or(DVec3::ZERO, |d| d * self.deck_gravity_g * G_M_S2)
    }

    /// A flat deck point (x round, y up off the floor, z across) in the
    /// station frame.
    pub fn warp(&self, x: f64, y: f64, z: f64) -> DVec3 {
        let r = self.deck_radius_m();
        let t = x / r;
        DVec3::new((r - y) * t.cos(), z, (r - y) * t.sin())
    }

    /// The flat deck's up at `x` (toward the axis), station frame.
    pub fn deck_up(&self, x: f64) -> DVec3 {
        let t = x / self.deck_radius_m();
        DVec3::new(-t.cos(), 0.0, -t.sin())
    }

    /// The deck's way round at `x`, station frame.
    pub fn deck_forward(&self, x: f64) -> DVec3 {
        let t = x / self.deck_radius_m();
        DVec3::new(-t.sin(), 0.0, t.cos())
    }

    /// Where the stations stand round a planet's centre `centre`, on the
    /// circle in the plane through `first` (a unit direction to the first)
    /// and `along` (the way round), and how each is turned before its spin:
    /// its +Y along the radial, so it stands on edge with its axis pointed
    /// at the planet.
    pub fn stations(&self, centre: DVec3, first: DVec3, along: DVec3) -> Vec<(DVec3, DQuat)> {
        let a = first.normalize();
        let b = (along - a * along.dot(a)).normalize();
        (0..self.count)
            .map(|k| {
                let t = TAU * k as f64 / self.count as f64;
                let out = a * t.cos() + b * t.sin();
                // +Y out from the planet, +X along the circle
                let x = -a * t.sin() + b * t.cos();
                let z = x.cross(out);
                let turn = DQuat::from_mat3(&glam::DMat3::from_cols(x, out, z));
                (centre + out * self.orbit_m, turn)
            })
            .collect()
    }
}

impl Spec {
    /// The cutscene's circle (design 26), in the landing's system frame:
    /// since design 34 laid through the station the route flies by
    /// (`intro::RingFlyby`), and the time it is beside its hub. Without a
    /// fly-by, through where the camera first comes down past `orbit_m`
    /// round landing `k`, in the plane of its way, the nearest station
    /// `pass_m` round from that point, and when the camera crosses it, s
    /// into the voyage. A camera that never comes down past it gets the
    /// equator's.
    pub fn cutscene_stations(
        &self,
        voyage: &crate::intro::Voyage,
        k: usize,
    ) -> (Vec<(DVec3, DQuat)>, Option<f64>) {
        let l = &voyage.landings[k];
        // design 34: the route's fly-by laid its station; the rest round it
        if let Some(f) = l.flyby {
            return (self.stations(l.center, f.out, f.along), Some(f.t_beside));
        }
        let (from, to) = voyage.visits()[k];
        let mut last: Option<DVec3> = None;
        let mut v = from;
        while v < to {
            let eye = voyage.view_at(v).eye();
            if eye.sys == l.sys {
                let p = eye.p - l.center;
                if let Some(q) = last
                    && p.length() < self.orbit_m
                    && q.length() >= self.orbit_m
                {
                    let first = p.normalize();
                    let way = p - q;
                    let along =
                        (way - first * way.dot(first)).normalize_or(first.any_orthonormal_vector());
                    let a = self.pass_m / self.orbit_m;
                    let start = first * a.cos() + along * a.sin();
                    let along2 = along * a.cos() - first * a.sin();
                    return (self.stations(l.center, start, along2), Some(v));
                }
                last = Some(p);
            }
            v += 0.05;
        }
        (
            self.stations(l.center, l.u.any_orthonormal_vector(), l.u),
            None,
        )
    }
}

/// A deck cell's material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeckMat {
    Water,
    Path,
    Dirt,
    Grass,
    Meadow,
    Turf,
    Plank,
    Stone,
}

impl DeckMat {
    pub const ALL: [DeckMat; 8] = [
        DeckMat::Water,
        DeckMat::Path,
        DeckMat::Dirt,
        DeckMat::Grass,
        DeckMat::Meadow,
        DeckMat::Turf,
        DeckMat::Plank,
        DeckMat::Stone,
    ];

    /// Its texture in the settlement set.
    pub fn texture(self) -> &'static str {
        match self {
            DeckMat::Water => "still_water",
            DeckMat::Path => "flag",
            DeckMat::Dirt => "dirt",
            DeckMat::Grass => "grass",
            DeckMat::Meadow => "meadow",
            DeckMat::Turf => "turf",
            DeckMat::Plank => "plank",
            DeckMat::Stone => "stone",
        }
    }

    /// Whether it takes Solaria's yellow-green tint.
    pub fn green(self) -> bool {
        matches!(self, DeckMat::Grass | DeckMat::Meadow | DeckMat::Turf)
    }
}

/// One cell's column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// Its top, metres off the floor's datum (whole layers but the water's).
    pub top: f32,
    pub top_mat: DeckMat,
    pub side_mat: DeckMat,
}

/// The mockup's hash of two integers, 0..1.
fn hash2(a: i64, b: i64) -> f64 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    f64::from(x) / 4_294_967_296.0
}

/// What stands on a cell besides its ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    /// An orchard tree, its variant.
    Tree(u32),
    /// A lamp post.
    Lamp,
}

/// The deck: one column a cell, `cells_round` by `rows`, in packed arrays.
#[derive(Clone, Debug)]
pub struct Deck {
    pub cells_round: u32,
    pub half_rows: i32,
    pub columns: Vec<Column>,
    /// What stands where: (i, j, the thing, its foot in the flat deck frame).
    pub things: Vec<(u32, i32, Thing, [f64; 3])>,
}

/// Paths cross the deck every this many cells; a lamp every so many cells.
const CROSS_EVERY: u32 = 14;
const LAMP_EVERY: u32 = 8;
const TERRACE_LAMP_EVERY: u32 = 12;

impl Deck {
    /// The deck laid by the mockup's rules (design 25 v26).
    pub fn lay(spec: &Spec) -> Self {
        let n = spec.cells_round;
        let h = spec.half_rows;
        let mut columns = Vec::with_capacity((n as usize) * spec.rows() as usize);
        let mut things = Vec::new();
        for j in -h..=h {
            for i in 0..n {
                let (x, z) = cell_centre(i, j);
                let a = j.unsigned_abs() as i32;
                let cross = i % CROSS_EVERY == 0;
                let k = hash2(i64::from(i) * 3, i64::from(j) + 40);
                let col = if j == 0 && !cross {
                    Column {
                        top: -0.35,
                        top_mat: DeckMat::Water,
                        side_mat: DeckMat::Dirt,
                    }
                } else if a == 1 || cross {
                    if j == 1 && i % LAMP_EVERY == LAMP_EVERY / 2 {
                        things.push((i, j, Thing::Lamp, [x, 0.0, z + 0.6]));
                    }
                    Column {
                        top: 0.0,
                        top_mat: DeckMat::Path,
                        side_mat: DeckMat::Dirt,
                    }
                } else if a <= 6 {
                    // raised plank beds a layer up, every third a crop bed at the path's level
                    let bed = (i / 3) % 3 != 1;
                    let top = if bed { 1.0 } else { 0.0 };
                    if bed && k > 0.86 {
                        things.push((i, j, Thing::Tree(variant(i, j)), [x, top as f64, z]));
                    }
                    Column {
                        top,
                        top_mat: if !bed {
                            DeckMat::Turf
                        } else if k > 0.55 {
                            DeckMat::Meadow
                        } else {
                            DeckMat::Grass
                        },
                        side_mat: if bed { DeckMat::Plank } else { DeckMat::Dirt },
                    }
                } else {
                    // the terraces: dressed stone two, three and four layers up
                    let top = (a - 5) as f32;
                    if k > if a == h { 0.9 } else { 0.8 } {
                        things.push((i, j, Thing::Tree(variant(i, j)), [x, top as f64, z]));
                    } else if a == h
                        && i % TERRACE_LAMP_EVERY == if j > 0 { 0 } else { TERRACE_LAMP_EVERY / 2 }
                    {
                        things.push((i, j, Thing::Lamp, [x, top as f64, z]));
                    }
                    Column {
                        top,
                        top_mat: if k > 0.5 {
                            DeckMat::Turf
                        } else {
                            DeckMat::Grass
                        },
                        side_mat: DeckMat::Stone,
                    }
                };
                columns.push(col);
            }
        }
        Self {
            cells_round: n,
            half_rows: h,
            columns,
            things,
        }
    }

    /// The column at (i, j), `i` wrapped round the ring; `None` off the deck's
    /// rows (the hull's wall).
    pub fn at(&self, i: i64, j: i32) -> Option<&Column> {
        if j.abs() > self.half_rows {
            return None;
        }
        let n = i64::from(self.cells_round);
        let i = i.rem_euclid(n) as usize;
        let row = (j + self.half_rows) as usize;
        self.columns.get(row * self.cells_round as usize + i)
    }

    /// The cell across a cell's side `k` (0 at +x, then every 60 degrees
    /// toward +z), wrapped.
    pub fn neighbour(&self, i: u32, j: i32, k: u32) -> (i64, i32) {
        let (x, z) = cell_centre(i, j);
        let a = f64::from(k) * PI / 3.0;
        let (nx, nz) = (x + CELL_M * a.cos(), z + CELL_M * a.sin());
        let nj = (nz / row_m()).round() as i32;
        let ni = (nx / CELL_M - 0.5 * parity(nj)).round() as i64;
        (ni, nj)
    }
}

fn variant(i: u32, j: i32) -> u32 {
    (hash2(i64::from(i) * 7 + 3, i64::from(j) * 13) * 4.0) as u32 % 4
}

/// Odd rows are shifted half a cell round the ring.
fn parity(j: i32) -> f64 {
    f64::from(j.rem_euclid(2))
}

/// A cell's centre on the flat deck: x round the ring, z across.
pub fn cell_centre(i: u32, j: i32) -> (f64, f64) {
    (
        CELL_M * (f64::from(i) + 0.5 * parity(j)),
        row_m() * f64::from(j),
    )
}

/// Triangles by part, station frame, smooth or hard normals as built.
#[derive(Clone, Debug, Default)]
pub struct Buf {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl Buf {
    fn vertex(&mut self, p: DVec3, n: DVec3, uv: [f64; 2], c: [f32; 4]) -> u32 {
        let k = self.positions.len() as u32;
        self.positions.push(p.as_vec3().to_array());
        self.normals
            .push(n.normalize_or_zero().as_vec3().to_array());
        self.uvs.push([uv[0] as f32, uv[1] as f32]);
        self.colours.push(c);
        k
    }

    /// A triangle wound so its face looks along its vertices' normals.
    fn tri(&mut self, v: [(DVec3, DVec3, [f64; 2]); 3], c: [f32; 4]) {
        let face = (v[1].0 - v[0].0).cross(v[2].0 - v[0].0);
        if face.length_squared() < 1e-12 {
            return;
        }
        let along = v[0].1 + v[1].1 + v[2].1;
        let order = if face.dot(along) < 0.0 {
            [0, 2, 1]
        } else {
            [0, 1, 2]
        };
        for o in order {
            let (p, n, uv) = v[o];
            let k = self.vertex(p, n, uv, c);
            self.indices.push(k);
        }
    }

    fn quad(&mut self, v: [(DVec3, DVec3, [f64; 2]); 4], c: [f32; 4]) {
        self.tri([v[0], v[1], v[2]], c);
        self.tri([v[0], v[2], v[3]], c);
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Another buffer's triangles added, moved by `at` (a station-frame
    /// place and turn) and tinted.
    pub fn append(&mut self, other: &Buf) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.colours.extend_from_slice(&other.colours);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }
}

const WHITE: [f32; 4] = [1.0; 4];

/// A texture's repeat, metres (the settlement manifest's 2 m; the hull's 3 m storey).
const REPEAT_M: f64 = 2.0;
const HULL_REPEAT_M: f64 = 3.0;

/// The deck's cells from `i0` up to `i1` round the ring, meshed: each
/// column's top a hex and each side faced down to its neighbour where that
/// is lower, carried onto the cylinder; by material.
pub fn mesh_deck(spec: &Spec, deck: &Deck, i0: u32, i1: u32) -> Vec<(DeckMat, Buf)> {
    let mut out: Vec<(DeckMat, Buf)> = DeckMat::ALL.iter().map(|m| (*m, Buf::default())).collect();
    let r = corner_m();
    let corner = |x: f64, z: f64, k: u32| {
        let a = PI / 6.0 + f64::from(k) * PI / 3.0;
        (x + r * a.cos(), z + r * a.sin())
    };
    for j in -deck.half_rows..=deck.half_rows {
        for i in i0..i1 {
            let col = *deck.at(i64::from(i), j).expect("on the deck");
            let (x, z) = cell_centre(i, j);
            let top = f64::from(col.top);
            let up = spec.deck_up(x);
            // the top: a fan of six
            let buf = &mut out[col.top_mat as usize].1;
            let c = spec.warp(x, top, z);
            let uv = |px: f64, pz: f64| [px / REPEAT_M, pz / REPEAT_M];
            for k in 0..6 {
                let (ax, az) = corner(x, z, k);
                let (bx, bz) = corner(x, z, (k + 1) % 6);
                buf.tri(
                    [
                        (c, up, uv(x, z)),
                        (spec.warp(ax, top, az), spec.deck_up(ax), uv(ax, az)),
                        (spec.warp(bx, top, bz), spec.deck_up(bx), uv(bx, bz)),
                    ],
                    WHITE,
                );
            }
            // the sides, down to a lower neighbour or the foot
            for k in 0..6 {
                let (ni, nj) = deck.neighbour(i, j, k);
                let low = match deck.at(ni, nj) {
                    Some(n) if n.top < col.top => f64::from(n.top),
                    Some(_) => continue,
                    // the edge rows meet the hull's wall: no face
                    None => continue,
                };
                // the side between the corners either side of the neighbour's way
                let (ax, az) = corner(x, z, (k + 5) % 6);
                let (bx, bz) = corner(x, z, k);
                let a = f64::from(k) * PI / 3.0;
                let flat_n = (a.cos(), a.sin());
                let n_at =
                    |px: f64| spec.deck_forward(px) * flat_n.0 + DVec3::new(0.0, flat_n.1, 0.0);
                let side = &mut out[col.side_mat as usize].1;
                let along = |px: f64, pz: f64| (px * -flat_n.1 + pz * flat_n.0) / REPEAT_M;
                side.quad(
                    [
                        (
                            spec.warp(ax, top, az),
                            n_at(ax),
                            [along(ax, az), -top / REPEAT_M],
                        ),
                        (
                            spec.warp(bx, top, bz),
                            n_at(bx),
                            [along(bx, bz), -top / REPEAT_M],
                        ),
                        (
                            spec.warp(bx, low, bz),
                            n_at(bx),
                            [along(bx, bz), -low / REPEAT_M],
                        ),
                        (
                            spec.warp(ax, low, az),
                            n_at(ax),
                            [along(ax, az), -low / REPEAT_M],
                        ),
                    ],
                    WHITE,
                );
            }
        }
    }
    out.retain(|(_, b)| !b.is_empty());
    out
}

/// The hull's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HullMat {
    /// The skin and the walls' insides, with their windows.
    Hull,
    /// The glazing over the gardens.
    Glass,
    /// Beams, hoops, spine, spokes' trim.
    Iron,
}

/// A point of a cross-section: z across, h up from the deck, its normal.
#[derive(Clone, Copy, Debug)]
struct Sec {
    z: f64,
    h: f64,
    nz: f64,
    nh: f64,
    s: f64,
}

fn path(points: &[[f64; 4]]) -> Vec<Sec> {
    let mut s = 0.0;
    let mut out: Vec<Sec> = Vec::with_capacity(points.len());
    for (i, q) in points.iter().enumerate() {
        if i > 0 {
            let p = points[i - 1];
            s += ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
        }
        let l = (q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-9);
        out.push(Sec {
            z: q[0],
            h: q[1],
            nz: q[2] / l,
            nh: q[3] / l,
            s,
        });
    }
    out
}

impl Spec {
    fn p3(&self, th: f64, z: f64, h: f64) -> DVec3 {
        let r = self.deck_radius_m() - h;
        DVec3::new(r * th.cos(), z, r * th.sin())
    }

    fn n3(th: f64, nz: f64, nh: f64) -> DVec3 {
        DVec3::new(-nh * th.cos(), nz, -nh * th.sin())
    }

    /// The vault's inner surface at `a` (0 the +z wall's foot, pi the
    /// other's), pushed `off` along its outward normal: [z, h, nz, nh].
    fn vault_at(&self, a: f64, off: f64) -> [f64; 4] {
        let (zd, hv) = (self.half_width_m(), self.vault_m);
        let (z, h) = (zd * a.cos(), hv * a.sin());
        let (nz, nh) = (a.cos() / zd, a.sin() / hv);
        let l = (nz * nz + nh * nh).sqrt();
        [z + nz / l * off, h + nh / l * off, nz / l, nh / l]
    }

    fn arc(&self, a0: f64, a1: f64, n: u32, off: f64, inward: bool) -> Vec<[f64; 4]> {
        (0..=n)
            .map(|i| {
                let q = self.vault_at(a0 + (a1 - a0) * f64::from(i) / f64::from(n), off);
                if inward {
                    [q[0], q[1], -q[2], -q[3]]
                } else {
                    q
                }
            })
            .collect()
    }

    /// The glazing's start up the wall: where the vault reaches `wall_m`.
    fn glass_from(&self) -> f64 {
        (self.wall_m / self.vault_m).asin()
    }

    fn sweep(&self, buf: &mut Buf, p: &[Sec], steps: u32, repeat: f64, c: [f32; 4]) {
        let rd = self.deck_radius_m();
        for k in 0..steps {
            let t0 = TAU * f64::from(k) / f64::from(steps);
            let t1 = TAU * f64::from(k + 1) / f64::from(steps);
            let (u0, u1) = (t0 * rd / repeat, t1 * rd / repeat);
            for w in p.windows(2) {
                let v = |th: f64, q: &Sec, u: f64| {
                    (
                        self.p3(th, q.z, q.h),
                        Self::n3(th, q.nz, q.nh),
                        [u, q.s / repeat],
                    )
                };
                buf.quad(
                    [
                        v(t0, &w[0], u0),
                        v(t1, &w[0], u1),
                        v(t1, &w[1], u1),
                        v(t0, &w[1], u0),
                    ],
                    c,
                );
            }
        }
    }

    /// A rounded rib along a cross-section path at ring angle `th`.
    fn rib(&self, buf: &mut Buf, p: &[Sec], th: f64, hw: f64, d: f64) {
        const S: [[f64; 4]; 6] = [
            [-1.0, 0.0, -1.0, 0.0],
            [-1.0, 0.55, -0.8, 0.6],
            [-0.6, 1.0, -0.3, 1.0],
            [0.6, 1.0, 0.3, 1.0],
            [1.0, 0.55, 0.8, 0.6],
            [1.0, 0.0, 1.0, 0.0],
        ];
        let t3 = DVec3::new(-th.sin(), 0.0, th.cos());
        let at = |q: &Sec, c: [f64; 4]| {
            let b = self.p3(th, q.z, q.h);
            let n = Self::n3(th, q.nz, q.nh);
            (
                b + n * c[1] * d + t3 * c[0] * hw,
                n * c[3] + t3 * c[2],
                [c[0] * hw, q.s],
            )
        };
        for w in p.windows(2) {
            for k in 0..S.len() - 1 {
                buf.quad(
                    [
                        at(&w[0], S[k]),
                        at(&w[0], S[k + 1]),
                        at(&w[1], S[k + 1]),
                        at(&w[1], S[k]),
                    ],
                    WHITE,
                );
            }
        }
    }

    /// The outer skin's path on one side (`side` 1 or -1): down the vault's
    /// offset to the wall's foot, round a corner, the flat underside to the middle.
    fn outer(&self, side: f64, steps: u32) -> Vec<[f64; 4]> {
        let (zd, t, under) = (self.half_width_m(), self.hull_m, -self.under_m);
        let rc = 4.0;
        let mut o = self.arc(self.glass_from(), 0.0, steps, t, false);
        for i in 0..=6 {
            let b = f64::from(i) / 6.0 * PI / 2.0;
            o.push([
                zd + t - rc + rc * b.cos(),
                under + rc - rc * b.sin(),
                b.cos(),
                -b.sin(),
            ]);
        }
        o.push([0.0, under, 0.0, -1.0]);
        o.into_iter()
            .map(|q| [q[0] * side, q[1], q[2] * side, q[3]])
            .collect()
    }

    /// The hull swept round the ring in `steps`: its walls and skin, the
    /// rim beams, the glazing, the crown spine, and (when `hoops`) a hoop
    /// every `hoop_every` cells.
    pub fn mesh_hull(&self, steps: u32, hoops: bool) -> Vec<(HullMat, Buf)> {
        let (mut hull, mut glass, mut iron) = (Buf::default(), Buf::default(), Buf::default());
        let a1 = self.glass_from();
        let fine = if steps > 200 { 10 } else { 5 };
        for side in [1.0, -1.0] {
            let zd = self.half_width_m();
            let mut inner = vec![[zd, -2.5, -1.0, 0.0]];
            inner.extend(self.arc(0.0, a1, fine, 0.0, true));
            let inner: Vec<[f64; 4]> = inner
                .into_iter()
                .map(|q| [q[0] * side, q[1], q[2] * side, q[3]])
                .collect();
            self.sweep(&mut hull, &path(&inner), steps, HULL_REPEAT_M, WHITE);
            self.sweep(
                &mut hull,
                &path(&self.outer(side, fine)),
                steps,
                HULL_REPEAT_M,
                WHITE,
            );
            // the rim beam: a rounded rail capping the wall
            let q = self.vault_at(a1, self.hull_m / 2.0);
            let rim: Vec<[f64; 4]> = (0..=10)
                .map(|i| {
                    let b = f64::from(i) / 10.0 * TAU;
                    [
                        q[0] * side + 1.9 * b.cos(),
                        q[1] + 1.9 * b.sin(),
                        b.cos(),
                        b.sin(),
                    ]
                })
                .collect();
            self.sweep(&mut iron, &path(&rim), steps, 1.0, WHITE);
        }
        let over = self.arc(a1, PI - a1, if steps > 200 { 24 } else { 10 }, 0.0, true);
        self.sweep(&mut glass, &path(&over), steps, HULL_REPEAT_M, WHITE);
        // the crown spine the spokes land on: a low rounded keel outside
        let spine: Vec<[f64; 4]> = (0..=8)
            .map(|i| {
                let b = f64::from(i) / 8.0 * PI;
                [
                    1.8 * b.cos(),
                    self.vault_m - 0.3 + 1.5 * b.sin(),
                    b.cos() / 1.8,
                    b.sin() / 1.5,
                ]
            })
            .collect();
        self.sweep(&mut iron, &path(&spine), steps, 1.0, WHITE);
        if hoops {
            let mut i = 0;
            while i < self.cells_round {
                let th = TAU * f64::from(i) / f64::from(self.cells_round);
                self.rib(
                    &mut iron,
                    &path(&self.arc(a1 * 0.7, PI - a1 * 0.7, 28, 0.0, true)),
                    th,
                    0.55,
                    0.9,
                );
                let mut o = self.outer(1.0, 10);
                o.pop();
                let back: Vec<[f64; 4]> =
                    o.iter().rev().map(|q| [-q[0], q[1], -q[2], q[3]]).collect();
                o.extend(back);
                self.rib(&mut iron, &path(&o), th, 0.7, 0.8);
                i += self.hoop_every;
            }
        }
        vec![
            (HullMat::Hull, hull),
            (HullMat::Glass, glass),
            (HullMat::Iron, iron),
        ]
    }

    /// The hub with its dock and the spokes that flare into the crown spine,
    /// both ends closed (v26's caps), in the station frame.
    pub fn mesh_hub(&self) -> Vec<(HullMat, Buf)> {
        let (mut hull, mut iron) = (Buf::default(), Buf::default());
        // the hub: a six-sided loft along the axis, its sections scaled
        const LOFT: [(f64, f64, HullMat); 8] = [
            (-16.0, 0.6, HullMat::Iron),
            (-12.0, 1.0, HullMat::Hull),
            (12.0, 1.0, HullMat::Iron),
            (16.0, 0.55, HullMat::Hull),
            (30.0, 0.42, HullMat::Iron),
            (34.0, 0.6, HullMat::Iron),
            (36.0, 0.6, HullMat::Iron),
            (36.0, 0.0, HullMat::Iron),
        ];
        let hub_r = 6.0;
        let ring = |y: f64, s: f64| -> Vec<DVec3> {
            (0..6)
                .map(|k| {
                    let a = f64::from(k) * PI / 3.0;
                    DVec3::new(hub_r * s * a.cos(), y, hub_r * s * a.sin())
                })
                .collect()
        };
        for w in LOFT.windows(2) {
            let (a, b) = (ring(w[0].0, w[0].1), ring(w[1].0, w[1].1));
            let buf = if w[0].2 == HullMat::Hull {
                &mut hull
            } else {
                &mut iron
            };
            for k in 0..6 {
                let l = (k + 1) % 6;
                let mid = (a[k] + a[l] + b[k] + b[l]) / 4.0;
                let n = DVec3::new(mid.x, 0.0, mid.z);
                let len = (b[k] - a[k]).length();
                buf.quad(
                    [
                        (a[k], n, [0.0, 0.0]),
                        (a[l], n, [1.0, 0.0]),
                        (b[l], n, [1.0, len / 3.0]),
                        (b[k], n, [0.0, len / 3.0]),
                    ],
                    WHITE,
                );
            }
        }
        // the hub's dock end closed
        let foot = ring(-16.0, 0.6);
        for k in 0..6 {
            iron.tri(
                [
                    (DVec3::new(0.0, -16.0, 0.0), DVec3::NEG_Y, [0.5, 0.5]),
                    (foot[k], DVec3::NEG_Y, [0.0, 0.0]),
                    (foot[(k + 1) % 6], DVec3::NEG_Y, [1.0, 0.0]),
                ],
                WHITE,
            );
        }
        // the spokes, in the deck's mid-plane, flaring into the spine
        let r_end = self.deck_radius_m() - self.vault_m - 1.0;
        let sec = |w: f64| -> [[f64; 2]; 6] {
            [
                [-w / 2.0, 0.0],
                [-w / 4.0, w * 0.43],
                [w / 4.0, w * 0.43],
                [w / 2.0, 0.0],
                [w / 4.0, -w * 0.43],
                [-w / 4.0, -w * 0.43],
            ]
        };
        for s in 0..self.spokes {
            let a = f64::from(s) * TAU / f64::from(self.spokes) + PI / 6.0;
            let (c, sn) = (a.cos(), a.sin());
            // across the spoke in the ring's plane, and along the axis
            let side = DVec3::new(-sn, 0.0, c);
            let at = |r: f64, q: [f64; 2]| {
                DVec3::new(c * r, 0.0, sn * r) + side * q[0] + DVec3::Y * q[1]
            };
            let tube = |buf_h: &mut Buf, buf_i: &mut Buf, r0: f64, r1: f64, w0: f64, w1: f64| {
                let (s0, s1) = (sec(w0), sec(w1));
                for k in 0..6 {
                    let l = (k + 1) % 6;
                    let n = side * (s0[k][0] + s0[l][0]) + DVec3::Y * (s0[k][1] + s0[l][1]);
                    let len = r1 - r0;
                    let buf = if k % 3 == 1 { &mut *buf_i } else { &mut *buf_h };
                    buf.quad(
                        [
                            (at(r0, s0[k]), n, [0.0, 0.0]),
                            (at(r1, s1[k]), n, [len / 3.0, 0.0]),
                            (at(r1, s1[l]), n, [len / 3.0, 1.0]),
                            (at(r0, s0[l]), n, [0.0, 1.0]),
                        ],
                        WHITE,
                    );
                }
            };
            tube(&mut hull, &mut iron, 15.0, r_end - 10.0, 6.0, 6.0);
            tube(&mut hull, &mut iron, r_end - 10.0, r_end, 6.0, 10.0);
            // the flared end closed by a plate, with a skirt down onto the vault
            let plate = sec(10.0);
            let out = DVec3::new(c, 0.0, sn);
            let e = at(r_end, [0.0, 0.0]);
            for k in 0..6 {
                let l = (k + 1) % 6;
                iron.tri(
                    [
                        (e, out, [0.5, 0.5]),
                        (at(r_end, plate[k]), out, [0.0, 0.0]),
                        (at(r_end, plate[l]), out, [1.0, 0.0]),
                    ],
                    WHITE,
                );
                let down = |q: [f64; 2]| {
                    let zd = self.half_width_m();
                    self.deck_radius_m()
                        - self.vault_m * (1.0 - (q[1] / zd).powi(2)).max(0.0).sqrt()
                        - 0.05
                };
                let n = side * (plate[k][0] + plate[l][0]) + DVec3::Y * (plate[k][1] + plate[l][1]);
                iron.quad(
                    [
                        (at(r_end, plate[k]), n, [0.0, 0.0]),
                        (at(down(plate[k]), plate[k]), n, [0.8, 0.0]),
                        (at(down(plate[l]), plate[l]), n, [0.8, 1.0]),
                        (at(r_end, plate[l]), n, [0.0, 1.0]),
                    ],
                    WHITE,
                );
            }
            // the inner end capped at the hub
            let small = sec(6.0);
            let h0 = at(15.0, [0.0, 0.0]);
            for k in 0..6 {
                let l = (k + 1) % 6;
                iron.tri(
                    [
                        (h0, -out, [0.5, 0.5]),
                        (at(15.0, small[k]), -out, [0.0, 0.0]),
                        (at(15.0, small[l]), -out, [1.0, 0.0]),
                    ],
                    WHITE,
                );
            }
        }
        vec![(HullMat::Hull, hull), (HullMat::Iron, iron)]
    }

    /// The station as one cheap mesh for far off: the hull at a few steps
    /// round, the deck a flat band, the hub and spokes; the parts told apart
    /// by vertex colour over the hull's own texture (its plates and windows).
    pub fn mesh_far(&self) -> Buf {
        let mut out = Buf::default();
        let tint = |b: &Buf, c: [f32; 4]| {
            let mut b = b.clone();
            b.colours.iter_mut().for_each(|x| *x = c);
            b
        };
        for (mat, b) in self.mesh_hull(FAR_STEPS, false) {
            let c = match mat {
                HullMat::Hull => [0.82, 0.86, 0.8, 1.0],
                HullMat::Glass => [0.3, 0.44, 0.44, 1.0],
                HullMat::Iron => [0.55, 0.55, 0.52, 1.0],
            };
            out.append(&tint(&b, c));
        }
        // the gardens a green band on the deck, seen through the glazing
        let zd = self.half_width_m();
        let mut band = Buf::default();
        self.sweep(
            &mut band,
            &path(&[[-zd, 1.5, 0.0, 1.0], [zd, 1.5, 0.0, 1.0]]),
            96,
            HULL_REPEAT_M,
            WHITE,
        );
        out.append(&tint(&band, [0.62, 0.78, 0.3, 1.0]));
        for (mat, b) in self.mesh_hub() {
            let c = if mat == HullMat::Hull {
                [1.0; 4]
            } else {
                [0.55, 0.55, 0.52, 1.0]
            };
            out.append(&tint(&b, c));
        }
        out
    }
}

/// A station's turn and place in render terms: its base turn times its spin.
pub fn spun(turn: DQuat, angle: f64) -> DQuat {
    turn * DQuat::from_rotation_y(angle)
}

/// A flat deck foot carried into the station frame, as `f32` (station-local
/// metres, a few hundred at most).
pub fn foot(spec: &Spec, p: [f64; 3]) -> Vec3 {
    spec.warp(p[0], p[1], p[2]).as_vec3()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_cells_are_the_gold_standard() {
        let spec = Spec::shipped();
        assert_eq!(spec.cells_round, 532);
        // the arc between neighbours round the ring is exactly a cell
        let arc = spec.deck_radius_m() * TAU / f64::from(spec.cells_round);
        assert!((arc - CELL_M).abs() < 1e-12, "arc {arc}");
        // and the chord between two neighbours' centres, measured off the cylinder
        let a = spec.warp(cell_centre(10, 0).0, 0.0, 0.0);
        let b = spec.warp(cell_centre(11, 0).0, 0.0, 0.0);
        assert!(
            (a.distance(b) - 2.83298).abs() < 1e-4,
            "chord {}",
            a.distance(b)
        );
        // across: a neighbour in the next row is a cell's width away too
        let (x0, z0) = cell_centre(10, 0);
        let (x1, z1) = cell_centre(10, 1);
        let across = spec.warp(x0, 0.0, z0).distance(spec.warp(x1, 0.0, z1));
        assert!((across - CELL_M).abs() < 1e-3, "across {across}");
        assert!((row_m() - 2.4534).abs() < 1e-4);
        // the station is 480 m across and the deck about 46 m wide
        assert!((spec.deck_radius_m() - 239.871).abs() < 1e-3);
        assert!((2.0 * spec.half_width_m() - 45.8).abs() < 0.05);
        assert_eq!(spec.rows(), 19);
    }

    #[test]
    fn the_deck_wraps_with_no_seam() {
        let spec = Spec::shipped();
        let n = spec.cells_round;
        // the last cell's neighbour round is the first, a cell away
        let deck = Deck::lay(&spec);
        assert_eq!(deck.neighbour(n - 1, 0, 0), (i64::from(n), 0));
        assert!(deck.at(i64::from(n), 0) == deck.at(0, 0));
        let a = spec.warp(cell_centre(n - 1, 0).0, 0.0, 0.0);
        let b = spec.warp(cell_centre(n, 0).0, 0.0, 0.0);
        let c = spec.warp(cell_centre(0, 0).0, 0.0, 0.0);
        assert!(b.distance(c) < 1e-9);
        assert!((a.distance(c) - 2.83298).abs() < 1e-4);
        // every cell's six neighbours are each a cell away on the flat deck
        for j in [-3, 0, 1, 4] {
            for k in 0..6 {
                let (ni, nj) = deck.neighbour(5, j, k);
                let (x, z) = cell_centre(5, j);
                let (nx, nz) = cell_centre(ni as u32, nj);
                assert!(((nx - x).hypot(nz - z) - CELL_M).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_spin_is_half_a_day_and_the_deck_pulls_one_g() {
        let spec = Spec::shipped();
        assert!((spec.period_s() - f64::from(DAY_S) / 2.0).abs() < 1e-9);
        assert!((spec.spin_angle(spec.period_s(), 0.0)).abs() < 1e-9);
        assert!((spec.spin_angle(spec.period_s() / 4.0, 0.0) - PI / 2.0).abs() < 1e-9);
        assert!((spec.deck_gravity_g - 1.0).abs() < 1e-12);
        let on_deck = spec.warp(123.0, 0.0, 4.0);
        let g = spec.deck_gravity(on_deck);
        assert!((g.length() - G_M_S2).abs() < 1e-9);
        // toward the floor: outward from the axis, against the deck's up
        assert!(g.normalize().dot(spec.deck_up(123.0)) < -0.999);
    }

    #[test]
    fn the_deck_is_laid_and_meshed() {
        let spec = Spec::shipped();
        let deck = Deck::lay(&spec);
        assert_eq!(deck.columns.len(), 532 * 19);
        let trees = deck
            .things
            .iter()
            .filter(|t| matches!(t.2, Thing::Tree(_)))
            .count();
        let lamps = deck.things.iter().filter(|t| t.2 == Thing::Lamp).count();
        assert!(trees > 300 && lamps > 100, "{trees} trees, {lamps} lamps");
        let parts = mesh_deck(&spec, &deck, 0, 28);
        assert!(parts.iter().any(|(m, _)| *m == DeckMat::Water));
        for (_, b) in &parts {
            assert_eq!(b.indices.len() % 3, 0);
            // every vertex is on or above the deck's foot and under the hub
            for p in &b.positions {
                let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
                assert!(r < 242.0 && r > 230.0, "r {r}");
            }
        }
    }

    #[test]
    fn the_stations_stand_on_edge_round_the_planet() {
        let spec = Spec::shipped();
        let st = spec.stations(DVec3::ZERO, DVec3::X, DVec3::Z);
        assert_eq!(st.len(), 12);
        for (p, turn) in &st {
            assert!((p.length() - 7600.0).abs() < 1e-6);
            // the axis along the radial
            assert!((*turn * DVec3::Y).dot(p.normalize()) > 0.999_999);
        }
        // a hull clears its neighbours and the planet's air (Solaria 4,800 m, 1.2 R)
        assert!(spec.validate().is_ok());
        assert!(spec.orbit_m - spec.deck_radius_m() > 4800.0 * 1.2);
    }

    /// The cutscene's voyage, as the intro's own tests make it.
    fn voyage() -> crate::intro::Voyage {
        use crate::daylight::Clock;
        let clock = Clock::at(0, 22.0);
        let up_planet = DVec3::new(0.3, 0.8, -0.2).normalize();
        let camp_up = clock.sky_from_system().as_dquat().inverse() * up_planet;
        crate::intro::Voyage::new(
            &crate::system::System::shipped(),
            crate::intro::Start {
                clock,
                camp_up,
                ground_m: crate::intro::HOME_RADIUS_M + 12.0,
                home_generator: None,
            },
        )
    }

    /// The seconds of the cutscene a station is on screen big enough to
    /// read (its wheel over a twentieth of the frame's height), in a 60
    /// degree by 16:10 view; when it is first, s from the crossing; and the
    /// camera's speed as it crosses the stations' circle, m/s.
    fn ring_pass(spec: &Spec, v: &crate::intro::Voyage, big: f64) -> (f64, f64, f64) {
        let k = v
            .landings
            .iter()
            .position(|l| l.id == "solaria")
            .expect("solaria");
        let (at, crossed) = spec.cutscene_stations(v, k);
        let crossed = crossed.expect("it comes down past the circle");
        let (half_v, aspect) = (30f64.to_radians(), 1.6);
        let half_h = (half_v.tan() * aspect).atan();
        let reach = spec.deck_radius_m() + spec.hull_m;
        let sys = v.landings[k].sys;
        let (mut shown, mut first, mut t) = (0.0, f64::NAN, crossed - 15.0);
        let dt = 1.0 / 60.0;
        while t < crossed + 15.0 {
            let view = v.view_at(t);
            let eye = view.eye();
            let seen = eye.sys == sys
                && at.iter().any(|(p, _)| {
                    let c = view.look.inverse() * (*p - eye.p);
                    let ang = (reach / c.length()).asin();
                    // in front, its disc inside the view, and big enough to read
                    -c.z > 0.0
                        && (c.x / -c.z).atan().abs() < half_h + ang
                        && (c.y / -c.z).atan().abs() < half_v + ang
                        && ang > half_v / big
                });
            if seen {
                shown += dt;
                if first.is_nan() {
                    first = t;
                }
            }
            t += dt;
        }
        let a = v.view_at(crossed - 0.05).eye().p;
        let b = v.view_at(crossed + 0.05).eye().p;
        (shown, first - crossed, a.distance(b) / 0.1)
    }

    /// Design 34 (the owner: "Can we have a flyby of one of the garden
    /// rings?"): the camera frames one station large, its wheel over two
    /// thirds of the frame's height, for 8 to 12 s; the saucer passes
    /// within 100 m of its hull and never into it, the camera never within
    /// 100 m of one; and the voyage is at most 10 s longer than its 182.4 s
    /// before.
    #[test]
    fn the_cutscene_flies_by_a_ring() {
        let spec = Spec::shipped();
        let v = voyage();
        let (shown, _, speed) = ring_pass(&spec, &v, 1.5);
        let (wide, _, _) = ring_pass(&spec, &v, 6.0);
        println!(
            "flyby: large {shown:.2} s, on screen {wide:.2} s, {speed:.0} m/s, voyage {:.2} s",
            v.duration
        );
        assert!((8.0..=12.0).contains(&shown), "large {shown:.2} s");
        assert!(speed < 100.0, "crossing at {speed:.0} m/s");
        assert!(v.duration <= 182.4 + 10.05, "{:.2} s", v.duration);
        let k = v.landings.iter().position(|l| l.id == "solaria").unwrap();
        let (at, crossed) = spec.cutscene_stations(&v, k);
        let crossed = crossed.unwrap();
        let hull = |p: DVec3, turn: &DQuat, q: DVec3| {
            // the station frame: the hull is a torus round its axis
            let q = turn.inverse() * (q - p);
            let round = DVec3::new(q.x, 0.0, q.z).length();
            DVec3::new(round - spec.deck_radius_m(), q.y, 0.0).length()
        };
        let (mut eye_near, mut ship_near) = (f64::INFINITY, f64::INFINITY);
        let mut when = 0.0;
        let mut t = crossed - 20.0;
        while t < crossed + 20.0 {
            let eye = v.view_at(t).eye().p;
            let ship = v.ship_at(t).p;
            for (p, turn) in &at {
                if hull(*p, turn, eye) < eye_near {
                    when = t;
                }
                eye_near = eye_near.min(hull(*p, turn, eye));
                ship_near = ship_near.min(hull(*p, turn, ship));
            }
            t += 1.0 / 60.0;
        }
        let out = spec.vault_m.max(spec.hull_m + spec.under_m);
        println!(
            "nearest the hull: camera {eye_near:.0} m at {when:.2} s, saucer {ship_near:.0} m"
        );
        assert!(eye_near > out + 100.0, "camera {eye_near:.0} m from a hull");
        assert!(
            ship_near > out + 20.0 && ship_near < out + 100.0,
            "saucer {ship_near:.0} m from a hull"
        );
    }
}
