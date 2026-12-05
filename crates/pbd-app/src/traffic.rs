//! Metropoline's traffic (`intro-cutscene` design 29; the owner: "I want
//! other random low poly spaceships (not flying saucers) to be transiting
//! around the planet like a proper city planet"): the baked ships of
//! `metropoline_ships.glb` flying lanes over the city while the live
//! planet's generator is an ecumenopolis.
//!
//! The lanes are a grid (design 29, the owner: "traffic pattern on
//! metropoline should be grid like"): avenues along the lattice's three
//! axes from node to node of a lattice over the lots (about 725 m apart),
//! fitted to the hex lots as the sphere allows. Each of the six ways flies
//! its own layer, 24 m apart over the tallest building any lot along the
//! route may carry, so the traffic stacks as a 3D street grid; a ship turns
//! at a crossing, climbing or dropping to its new way's layer there. No
//! leg passes a spire's lot. At a few nodes a vertical shaft runs from over
//! the city to 6 km: the orbit-to-ground lanes. The cutscene's avenue
//! carries its own lanes. Every ship's place is a pure function of the
//! seed and the clock, so nothing is remembered from frame to frame and
//! nothing is saved.
//!
//! Every appearance is a screen-door fade over a fixed time (CLAUDE.md, no
//! pop-in): a lane coming into reach fades its ships in and one leaving
//! fades them out; a ship fades in over its first second on its lane and
//! out over its last. Lit as the terrain is, their windows and running
//! lights burning at night; past a few hundred metres at night each ship
//! is also a running light held at a couple of pixels, so from orbit the
//! traffic reads as moving lights.

use crate::field_light::{Faded, GlowsAtNight, LitByField, LitLikeTerrain};
use crate::planet::lattice::Lattice;
use crate::planet::{PlanetRenderFrame, generator_version, planet_radius, terrain_config};
use crate::towns::TownRoot;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_core::ecumenopolis;
use pbd_core::scatter::{hash, roll};
use std::collections::BTreeMap;

const SHIPS: &[u8] = include_bytes!("../../../assets/models/props/metropoline_ships.glb");
const SHIPS_RON: &str = include_str!("../../../assets/models/props/metropoline_ships.ron");

/// Lanes start at points this many levels over the lots' (4 on 4004:
/// about 725 m apart).
const LANE_LEVELS: u8 = 5;
/// How far round the eye's ground point lanes are kept, m, and that much
/// more per metre of its height, to at most [`REACH_MAX_M`].
const REACH_M: f32 = 4_000.0;
const REACH_MAX_M: f32 = 26_000.0;
/// The most lanes flown at once, the nearest kept.
const MAX_LANES: usize = 160;
/// How long a lane's ships fade in or out as it comes into or leaves
/// reach, s, and a ship at its lane's two ends.
const FADE_S: f32 = 0.8;
const END_S: f64 = 1.0;
/// How often the lanes in reach are looked for, s.
const LOOK_S: f32 = 0.5;
/// The running light's size at night, pixels.
const BEACON_PX: f32 = 2.2;
/// The day's glint, pixels.
const GLINT_PX: f32 = 1.4;
/// Past this from the eye a ship is its sprite, within it its mesh, m, and
/// how long the hand-over between them takes, s (design 29, the owner:
/// "traffic viewed from orbit are just billboard particles").
const MESH_M: f32 = 1_500.0;
const HANDOVER_S: f32 = 0.6;
/// The climbing lanes' top, m over the radius.
const CLIMB_TOP_M: f32 = 6_000.0;
/// The avenue's lanes' keys: a face no lattice point has.
const AVENUE_FACE: u8 = 250;
/// How brightly the windows burn at night (the glow map's gain).
const GLOW: f32 = 2.5;

#[derive(serde::Deserialize)]
struct ShipRow {
    model: String,
    #[allow(dead_code)]
    part: String,
    texture: String,
    glow: Option<String>,
    length_m: f32,
}

/// How much room every ship keeps from the saucer's hull and from the
/// camera, m (design 52 round 2, the owner: "clipping through space ship").
pub const CLEAR_M: f32 = 30.0;

/// What the traffic keeps clear of besides the camera: each a place in the
/// render world and its hull's radius, m. The intro cutscene sets the
/// saucer's every frame before [`sync`]; empty in play.
#[derive(Resource, Default, Clone, Debug)]
pub struct KeepClear(pub Vec<(Vec3, f32)>);

/// A ship's place `p` (planet frame, m), flying along `heading`, made way
/// for everything in `keep` (planet frame, each with its radius: its hull's,
/// the ship's half length and [`CLEAR_M`] together): it is moved aside,
/// square to its heading, away from the side the keep is on, so it passes
/// at least the radius off. Along its heading a ship `a` from a keep is
/// kept `rho = r (1 - (a / 2r)^2)` aside (with `a` that is never under `r`
/// from the keep, and it eases in over twice the radius: no sudden step as
/// it enters); one `x` aside is set at
/// `rho + x^2 / (4 rho)` when nearer than `2 rho`: never under `rho`, the
/// same at `2 rho` and no faster there. The side it goes to stays the side
/// it was on as it passes, so it eases out and back, never swings round;
/// one dead on the line goes up (the planet's up, off its heading).
pub fn make_way(p: Vec3, heading: Vec3, keep: &[(Vec3, f32)]) -> Vec3 {
    let h = heading.normalize_or(Vec3::X);
    let mut p = p;
    for &(c, r) in keep {
        if r <= 0.0 {
            continue;
        }
        let d = p - c;
        let a = d.dot(h);
        if a.abs() >= 2.0 * r {
            continue;
        }
        let u = a / (2.0 * r);
        let rho = r * (1.0 - u * u);
        let side = d - h * a;
        let x = side.length();
        if x >= 2.0 * rho {
            continue;
        }
        let away = if x > 1e-3 {
            side / x
        } else {
            let up = p.normalize_or(Vec3::Y);
            (up - h * up.dot(h)).normalize_or(h.any_orthonormal_vector())
        };
        p = c + h * a + away * (rho + x * x / (4.0 * rho));
    }
    p
}

/// One ship on a lane: its model, speed, where in its run it is at time 0
/// (a share), and which way it flies.
#[derive(Clone, Debug)]
struct Run {
    model: usize,
    speed_m_s: f32,
    phase: f64,
    reverse: bool,
}

/// A lane: a path of points (planet-local, m) and the level heading flown
/// along each leg (a leg that only climbs or drops keeps the next one's),
/// with its ships.
#[derive(Clone, Debug)]
struct Lane {
    points: Vec<Vec3>,
    heads: Vec<Vec3>,
    /// Metres along the path to each point.
    along: Vec<f32>,
    runs: Vec<Run>,
}

impl Lane {
    fn new(points: Vec<Vec3>, heads: Vec<Vec3>, runs: Vec<Run>) -> Self {
        let mut along = vec![0.0];
        for w in points.windows(2) {
            along.push(along[along.len() - 1] + w[0].distance(w[1]));
        }
        Self {
            points,
            heads,
            along,
            runs,
        }
    }

    fn length_m(&self) -> f32 {
        self.along[self.along.len() - 1]
    }

    /// Where along it `s` metres from its start is (planet-local, m), and
    /// the level heading it flies there.
    fn at(&self, s: f32) -> (Vec3, Vec3) {
        let s = s.clamp(0.0, self.length_m());
        let k = self
            .along
            .windows(2)
            .position(|w| s <= w[1])
            .unwrap_or(self.points.len().saturating_sub(2));
        let span = (self.along[k + 1] - self.along[k]).max(1e-3);
        let f = (s - self.along[k]) / span;
        (self.points[k].lerp(self.points[k + 1], f), self.heads[k])
    }
}

/// The six ways along the lattice's three axes, as steps of a face's
/// (i, j): the city's grid of avenues on the hex lots (design 29, the
/// owner: "traffic pattern on metropoline should be grid like"). Each way
/// flies its own layer, so the grid stacks as a 3D street grid; the
/// opposite of way `k` is way `k + 3`.
const WAYS: [(i32, i32); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];
/// The layers' spacing, m, and how far the lowest stands over the tallest
/// building any lot along the route may carry.
const LAYER_M: f32 = 24.0;
const OVER_M: f32 = 20.0;
/// Legs a route turns through, at most.
const LEGS: usize = 7;

/// The grid route from one node of the lanes' lattice (none, or one): legs
/// along the lattice's axes from node to node, straight on or turning at an
/// intersection, each leg in its way's layer, climbing or dropping to the
/// next layer at the turn; never a leg whose ends or middle is a spire's
/// lot, never off the node's face. Or, at a few nodes, a vertical shaft up
/// to 6 km and down: the orbit-to-ground lanes. From the world's seed.
#[allow(clippy::too_many_arguments)]
fn route_from(
    world: u32,
    node: pbd_core::cell_key::Address,
    cfg: &pbd_core::planet_gen::TerrainConfig,
    eco: &ecumenopolis::Ecumenopolis,
    lane_levels: u8,
    models: usize,
) -> Option<Lane> {
    use pbd_core::cell_key::{Address, canonical, direction};
    let word = hash(world ^ u32::from(node.face) << 26 ^ node.i << 13 ^ node.j);
    let r = |k: u32| roll(word, k);
    let radius = cfg.radius_m;
    let side = 1i64 << node.level;
    let valid = |i: i64, j: i64| i >= 0 && j >= 0 && i + j <= side;
    let at = |i: i64, j: i64| {
        direction(Address {
            face: node.face,
            level: node.level,
            i: i as u32,
            j: j as u32,
        })
    };
    // whether a leg from (i, j) one step along (di, dj) passes a spire's lot:
    // every point of the spires' grid along it, as a lot's address
    let lot_level = node.level + lane_levels;
    let grid = lane_levels - eco.spire_levels;
    let steps = 1i64 << grid;
    let spire_on = |i: i64, j: i64, di: i64, dj: i64| {
        (0..=steps).any(|k| {
            let (gi, gj) = (i * steps + k * di, j * steps + k * dj);
            let lot = canonical(Address {
                face: node.face,
                level: lot_level,
                i: (gi as u32) << eco.spire_levels,
                j: (gj as u32) << eco.spire_levels,
            });
            ecumenopolis::spire(eco, cfg.seed, lot).is_some()
        })
    };
    let ground = |d: Vec3| ecumenopolis::ground_m(cfg, d).max(cfg.sea_level_m);
    let models = models.max(1);
    let pick = |k: u32| (roll(word, k) * models as f32) as usize % models;
    let (i0, j0) = (i64::from(node.i), i64::from(node.j));
    let tangent = |d: Vec3, toward: Vec3| (toward - d * toward.dot(d)).normalize_or(Vec3::X);
    if r(1) < 0.06 {
        // a shaft: straight up from over the city to 6 km
        let d = at(i0, j0);
        let low = ground(d) + 340.0;
        let head = d.any_orthonormal_vector();
        let runs = (0..2)
            .map(|k| Run {
                model: pick(10 + k),
                speed_m_s: 110.0 + 60.0 * r(20 + k),
                phase: f64::from(k) * 0.5 + 0.2 * f64::from(r(30 + k)),
                reverse: k == 1,
            })
            .collect();
        return Some(Lane::new(
            vec![d * (radius + low), d * (radius + CLIMB_TOP_M)],
            vec![head],
            runs,
        ));
    }
    if r(2) > 0.55 {
        return None;
    }
    // the legs: from node to node, straight on mostly, turning at a crossing
    let mut way = (r(3) * 6.0) as usize % 6;
    let (mut i, mut j) = (i0, j0);
    let mut nodes = vec![(i, j)];
    let mut ways = Vec::new();
    for leg in 0..LEGS as u32 {
        let roll_turn = roll(word, 40 + leg);
        let order: [usize; 5] = if roll_turn < 0.6 {
            [0, 1, 5, 2, 4]
        } else if roll_turn < 0.8 {
            [1, 0, 5, 2, 4]
        } else {
            [5, 0, 1, 4, 2]
        };
        let next = order.iter().map(|o| (way + o) % 6).find(|&w| {
            let (di, dj) = WAYS[w];
            let (ni, nj) = (i + i64::from(di), j + i64::from(dj));
            valid(ni, nj) && !spire_on(i, j, i64::from(di), i64::from(dj))
        });
        let Some(w) = next else {
            break;
        };
        way = w;
        i += i64::from(WAYS[w].0);
        j += i64::from(WAYS[w].1);
        nodes.push((i, j));
        ways.push(w);
    }
    if ways.len() < 2 {
        return None;
    }
    // the layers: over the tallest any lot along it may carry, and its ground
    let dirs: Vec<Vec3> = nodes.iter().map(|&(i, j)| at(i, j)).collect();
    let mut low = f32::MIN;
    for w in dirs.windows(2) {
        for f in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let d = w[0].lerp(w[1], f).normalize();
            low = low.max(ground(d) + ecumenopolis::tallest_m(eco, cfg, d));
        }
    }
    let layer = |w: usize| low + OVER_M + LAYER_M * w as f32;
    let mut points = Vec::new();
    let mut heads = Vec::new();
    for (k, &w) in ways.iter().enumerate() {
        let (a, b) = (dirs[k], dirs[k + 1]);
        let head = tangent(a, b);
        let h = radius + layer(w);
        if k > 0 {
            // the turn at the crossing: up or down to this way's layer
            heads.push(head);
        }
        points.push(a * h);
        // the leg, its middle on the great circle so it keeps its height
        heads.push(head);
        points.push((a + b).normalize() * h);
        heads.push(tangent((a + b).normalize(), b));
        points.push(b * h);
    }
    let speed = 35.0 + 25.0 * r(5);
    let runs = (0..2)
        .map(|k| Run {
            model: pick(10 + k),
            speed_m_s: speed + 6.0 * r(20 + k),
            phase: f64::from(k) * 0.5 + 0.2 * f64::from(r(30 + k)),
            reverse: false,
        })
        .collect();
    Some(Lane::new(points, heads, runs))
}

/// A ship's turn at `place` (planet-local, m) flying `heading` (design 45):
/// its up the planet's up there, its nose `heading` made level there, so it
/// flies level along its lane whatever vertical part a heading taken
/// elsewhere on the leg (or a chord) has. The model's forward is +x and its
/// up +y, so its +z is forward x up: a proper rotation, never the mirror
/// the turn was built from before (which pointed ships anywhere).
fn ship_turn(place: Vec3, heading: Vec3) -> Quat {
    use bevy::math::{DMat3, DQuat, DVec3};
    let up = place.as_dvec3().normalize_or(DVec3::Y);
    let h = heading.as_dvec3();
    let nose = (h - up * h.dot(up))
        .try_normalize()
        .unwrap_or_else(|| up.any_orthonormal_vector());
    let side = nose.cross(up);
    DQuat::from_mat3(&DMat3::from_cols(nose, up, side))
        .normalize()
        .as_quat()
}

type Key = (u8, u32, u32);

/// A lane laid on a thread: its key, and the lane if its point has one.
type Laid = (Key, Option<Lane>);

/// A lane flown: its ships' entities, its running lights', and its fade
/// (0 drawn whole, 1 gone) toward in or out.
struct Flown {
    lane: Lane,
    ships: Vec<Entity>,
    beacons: Vec<Entity>,
    /// Each ship's share drawn as its mesh (1) or as its sprite (0), moving
    /// over [`HANDOVER_S`] once it crosses [`MESH_M`].
    near: Vec<f32>,
    /// Each sprite's material is the night's light (true) or the day's glint.
    lit: Vec<bool>,
    gone: f32,
    leaving: bool,
}

/// The traffic standing and being laid.
#[derive(Resource, Default)]
pub struct Traffic {
    generator: Option<u32>,
    root: Option<Entity>,
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<StandardMaterial>>,
    /// Each model's half length, m.
    half_m: Vec<f32>,
    /// The sprite's quad, its night light and its day glint.
    beacon: Option<(
        Handle<Mesh>,
        Handle<StandardMaterial>,
        Handle<StandardMaterial>,
    )>,
    flown: BTreeMap<Key, Flown>,
    /// The lanes in reach, nearest first, last looked.
    wanted: Vec<(Key, Vec3)>,
    laying: Option<Task<Vec<Laid>>>,
    /// Keys looked at with no lane, so they are not laid again.
    empty: std::collections::BTreeSet<Key>,
    since: f32,
}

/// The camera as it is placed this frame, planet-centred: its place, its turn
/// and a pixel's size at a metre. Its `Transform`, never its
/// `GlobalTransform`, which is last frame's until propagation: [`sync`] runs
/// after the camera is placed and the render origin rebased, and a sprite
/// sized for last frame's camera is kilometres across when the camera has
/// jumped (`intro-cutscene` design 43, the white frame at a world's arrival).
fn viewer(world: &mut World) -> Option<(Vec3, Quat, f32)> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras = world.query_filtered::<(&Camera, &Transform, &Projection), With<Camera3d>>();
    let (camera, at, projection) = cameras.iter(world).find(|(c, _, _)| c.is_active)?;
    let fov = match projection {
        Projection::Perspective(p) => p.fov,
        _ => 1.0,
    };
    let height = camera
        .logical_viewport_size()
        .map_or(900.0, |s| s.y)
        .max(1.0);
    let pixel = 2.0 * (fov * 0.5).tan() / height;
    Some((
        (at.translation.as_dvec3() - centre).as_vec3(),
        at.rotation,
        pixel,
    ))
}

fn load(world: &mut World) {
    let rows: Vec<ShipRow> = ron::from_str(SHIPS_RON).expect("metropoline_ships.ron parses");
    let meshes = crate::models::read_glb(SHIPS).expect("metropoline_ships.glb reads");
    for row in rows {
        let mesh = meshes
            .iter()
            .find(|m| m.name == row.model)
            .unwrap_or_else(|| panic!("metropoline_ships.glb: no {}", row.model))
            .to_mesh();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        // with mip chains: nearest up close, averaged far off (design 28)
        let base = crate::mips::load(world, format!("textures/settlement/{}.png", row.texture));
        let glow = row
            .glow
            .map(|g| crate::mips::load(world, format!("textures/settlement/{g}.png")));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color_texture: Some(base),
                emissive: LinearRgba::rgb(GLOW, GLOW, GLOW),
                emissive_texture: glow,
                perceptual_roughness: 0.6,
                ..default()
            });
        let mut traffic = world.resource_mut::<Traffic>();
        traffic.meshes.push(mesh);
        traffic.materials.push(material);
        traffic.half_m.push(row.length_m * 0.5);
    }
    // the running light: a warm point, unlit and added to what is behind it
    let quad = world
        .resource_mut::<Assets<Mesh>>()
        .add(Rectangle::new(1.0, 1.0));
    let light = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: Color::from(LinearRgba::rgb(3.0, 2.4, 1.6)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
    // by day a small pale glint off the hull
    let glint = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: Color::from(LinearRgba::rgb(0.9, 0.85, 0.75)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
    world.resource_mut::<Traffic>().beacon = Some((quad, light, glint));
}

/// Take everything down (a switch of world).
fn clear(world: &mut World) {
    let mut traffic = world.resource_mut::<Traffic>();
    traffic.flown.clear();
    traffic.wanted.clear();
    traffic.laying = None;
    traffic.empty.clear();
    if let Some(root) = traffic.root.take()
        && let Ok(e) = world.get_entity_mut(root)
    {
        e.despawn();
    }
}

/// Keep the traffic flying round the eye while the live world is an
/// ecumenopolis. Runs in `PostUpdate` after the camera is placed and the
/// render origin rebased, before propagation (design 43): its sprites are
/// sized and turned for the camera of this frame.
pub fn sync(world: &mut World) {
    if !world.contains_resource::<Traffic>() {
        world.init_resource::<Traffic>();
    }
    let generator = generator_version();
    let cfg = *terrain_config();
    if world.resource::<Traffic>().generator != Some(generator) {
        clear(world);
        world.resource_mut::<Traffic>().generator = Some(generator);
    }
    let Some(eco) = cfg.ecumenopolis else {
        return;
    };
    if std::env::var_os("PBD_NO_TRAFFIC").is_some() {
        // MEASUREMENT (design 29): the traffic's frame cost, off against on
        return;
    }
    if world.resource::<Traffic>().meshes.is_empty() {
        load(world);
    }
    let Some((eye, eye_turn, pixel)) = viewer(world) else {
        return;
    };
    let radius = planet_radius();
    let dt = world.resource::<Time>().delta_secs();
    let now = world.resource::<Time>().elapsed_secs_f64();
    let sun = world
        .get_resource::<crate::sky::Sun>()
        .map_or(Vec3::Y, |s| s.direction());
    if world.resource::<Traffic>().root.is_none() {
        let centre = world
            .get_resource::<PlanetRenderFrame>()
            .map_or(Vec3::ZERO, |f| f.center.as_vec3());
        let root = world
            .spawn((
                Name::new("Traffic"),
                TownRoot,
                LitByField,
                LitLikeTerrain,
                GlowsAtNight,
                Transform::from_translation(centre),
                Visibility::default(),
            ))
            .id();
        world.resource_mut::<Traffic>().root = Some(root);
    }
    let root = world.resource::<Traffic>().root.expect("a root");
    let level = cfg.finest_level - eco.lot_levels - LANE_LEVELS;
    // Look for the lanes in reach.
    let look = {
        let mut t = world.resource_mut::<Traffic>();
        t.since += dt;
        let look = t.since >= LOOK_S || t.wanted.is_empty();
        if look {
            t.since = 0.0;
        }
        look
    };
    if look {
        let up = eye.normalize_or(Vec3::Y);
        let height = (eye.length() - radius).max(0.0);
        let reach = (REACH_M + height * 1.2).min(REACH_MAX_M);
        let cells = Lattice::default().cells_in_band(level, up, 0.0, reach / radius);
        let mut wanted: Vec<(f32, Key, Vec3)> = cells
            .iter()
            .map(|c| {
                let a = pbd_core::cell_key::canonical(c.point.into());
                let d = c.cell.direction;
                ((d * radius).distance(eye), (a.face, a.i, a.j), d)
            })
            .collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut t = world.resource_mut::<Traffic>();
        t.wanted = wanted.into_iter().map(|(_, k, d)| (k, d)).collect();
        let ships: usize = t.flown.values().map(|f| f.ships.len()).sum();
        debug!(
            "TRAFFIC {} lanes flown, {ships} ships, {} sites empty",
            t.flown.len(),
            t.empty.len()
        );
    }
    // Lay the lanes not yet looked at, on a thread.
    let done = {
        let mut t = world.resource_mut::<Traffic>();
        match t.laying.as_mut() {
            Some(task) => block_on(future::poll_once(task)).inspect(|_| t.laying = None),
            None => None,
        }
    };
    {
        let models = world.resource::<Traffic>().meshes.len();
        let mut t = world.resource_mut::<Traffic>();
        if t.laying.is_none() && done.is_none() {
            let todo: Vec<(Key, Vec3)> = t
                .wanted
                .iter()
                .filter(|(k, _)| !t.flown.contains_key(k) && !t.empty.contains(k))
                .take(48)
                .copied()
                .collect();
            if !todo.is_empty() {
                t.laying = Some(AsyncComputeTaskPool::get().spawn(async move {
                    let world_word = hash((cfg.seed ^ (cfg.seed >> 32)) as u32 ^ 0x7aff_1c00);
                    todo.into_iter()
                        .map(|(key, _)| {
                            let node = pbd_core::cell_key::Address {
                                face: key.0,
                                level,
                                i: key.1,
                                j: key.2,
                            };
                            (
                                key,
                                route_from(world_word, node, &cfg, &eco, LANE_LEVELS, models),
                            )
                        })
                        .collect()
                }));
            }
        }
    }
    let (quad, light, glint) = world.resource::<Traffic>().beacon.clone().expect("loaded");
    // The avenue the cutscene's saucer flies down (design 23y) carries its own
    // lanes, kept clear of the towers as it is: one under the saucer and two
    // over the camera, either way.
    let avenue = world
        .get_resource::<crate::ecumenopolis::Avenue>()
        .and_then(|a| a.0);
    let mut laid_now: Vec<(Key, Option<Lane>)> = done.unwrap_or_default();
    if let Some((a, b, _)) = avenue {
        let models = world.resource::<Traffic>().meshes.len();
        for (k, (across, height, speed)) in [
            (-18.0_f32, 40.0_f32, 30.0_f32),
            (16.0, 150.0, 42.0),
            (-4.0, 180.0, 55.0),
        ]
        .into_iter()
        .enumerate()
        {
            let key = (AVENUE_FACE, k as u32, 0);
            if world.resource::<Traffic>().flown.contains_key(&key) {
                continue;
            }
            let along = (b - a * a.dot(b)).normalize_or(Vec3::X);
            let side = a.cross(along).normalize_or(Vec3::Z);
            let start = (a * radius + side * across).normalize();
            let end = (b * radius + side * across).normalize();
            // over the highest ground along it
            let ground = (0..=20)
                .map(|i| {
                    let d = a.lerp(b, i as f32 / 20.0).normalize();
                    ecumenopolis::ground_m(&cfg, d)
                })
                .fold(cfg.sea_level_m, f32::max);
            let runs = (0..5)
                .map(|i| {
                    let w = hash(0xa7e0_0000 ^ (k as u32) << 8 ^ i);
                    Run {
                        model: (roll(w, 1) * models as f32) as usize % models.max(1),
                        speed_m_s: speed + 10.0 * roll(w, 2),
                        phase: f64::from(i) / 5.0 + 0.1 * f64::from(roll(w, 3)),
                        reverse: (k + i as usize).is_multiple_of(2),
                    }
                })
                .collect();
            laid_now.push((
                key,
                Some({
                    // down the avenue, its middles on the great circle
                    let h = radius + ground + height;
                    let points: Vec<Vec3> = (0..=8)
                        .map(|i| start.slerp(end, i as f32 / 8.0) * h)
                        .collect();
                    let heads = points
                        .windows(2)
                        .map(|w| (w[1] - w[0]).normalize_or(Vec3::X))
                        .collect();
                    Lane::new(points, heads, runs)
                }),
            ));
        }
    }
    if !laid_now.is_empty() {
        let laid = laid_now;
        for (key, lane) in laid {
            let Some(lane) = lane else {
                world.resource_mut::<Traffic>().empty.insert(key);
                continue;
            };
            let (meshes, materials) = {
                let t = world.resource::<Traffic>();
                (t.meshes.clone(), t.materials.clone())
            };
            let mut ships = Vec::new();
            let mut beacons = Vec::new();
            for run in &lane.runs {
                let ship = world
                    .spawn((
                        Name::new("Ship"),
                        Faded(1.0),
                        Transform::default(),
                        Visibility::Hidden,
                        ChildOf(root),
                    ))
                    .id();
                world.spawn((
                    Mesh3d(meshes[run.model].clone()),
                    MeshMaterial3d(materials[run.model].clone()),
                    Transform::default(),
                    ChildOf(ship),
                ));
                ships.push(ship);
                beacons.push(
                    world
                        .spawn((
                            Mesh3d(quad.clone()),
                            MeshMaterial3d(light.clone()),
                            bevy::light::NotShadowCaster,
                            Transform::default(),
                            Visibility::Hidden,
                            ChildOf(root),
                        ))
                        .id(),
                );
            }
            world.resource_mut::<Traffic>().flown.insert(
                key,
                Flown {
                    near: vec![0.0; ships.len()],
                    lit: vec![true; ships.len()],
                    lane,
                    ships,
                    beacons,
                    gone: 1.0,
                    leaving: false,
                },
            );
        }
    }
    // Which lanes fly: the nearest in reach; the rest fade out.
    let mut traffic = world
        .remove_resource::<Traffic>()
        .expect("traffic resource");
    let mut keep: std::collections::BTreeSet<Key> = traffic
        .wanted
        .iter()
        .map(|w| w.0)
        .filter(|k| traffic.flown.contains_key(k))
        .take(MAX_LANES)
        .collect();
    if avenue.is_some() {
        keep.extend((0..3).map(|k| (AVENUE_FACE, k, 0)));
    }
    // What the ships make way for (design 52 round 2): the camera and the
    // saucer, planet frame, each with its hull's radius.
    let centre = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let mut clear_of = vec![(eye, 0.0_f32)];
    if let Some(k) = world.get_resource::<KeepClear>() {
        clear_of.extend(k.0.iter().map(|&(at, r)| (at - centre, r)));
    }
    // MEASUREMENT (design 52 round 2): `PBD_TRAFFIC_CLEAR=1` logs each
    // frame the least room between a ship's hull and the camera or the
    // saucer's, before and after the ships make way
    let trace = std::env::var_os("PBD_TRAFFIC_CLEAR").is_some();
    let (mut least_before, mut least_after) = (f32::MAX, f32::MAX);
    // MEASUREMENT (design 29): every ship a mesh however far, the traffic
    // as it was before its sprites, for the cost against them
    let all_meshes = std::env::var_os("PBD_TRAFFIC_ALL_MESHES").is_some();
    let step = dt / FADE_S;
    let mut gone = Vec::new();
    for (key, flown) in traffic.flown.iter_mut() {
        flown.leaving = !keep.contains(key);
        let goal = if flown.leaving { 1.0 } else { 0.0 };
        flown.gone = (flown.gone + (goal - flown.gone).clamp(-step, step)).clamp(0.0, 1.0);
        if flown.leaving && flown.gone >= 1.0 {
            gone.push(*key);
            continue;
        }
        for (n, ((run, &ship), &beacon)) in flown
            .lane
            .runs
            .iter()
            .zip(&flown.ships)
            .zip(&flown.beacons)
            .enumerate()
        {
            let length = flown.lane.length_m();
            let total = f64::from(length / run.speed_m_s);
            let u = (run.phase + now / total).rem_euclid(1.0);
            let (t_in, t_out) = (u * total, (1.0 - u) * total);
            let ends = 1.0 - (t_in.min(t_out) / END_S).min(1.0);
            let fade = flown.gone.max(ends as f32);
            let s = if run.reverse { 1.0 - u } else { u } as f32 * length;
            let (p, mut forward) = flown.lane.at(s);
            if run.reverse {
                forward = -forward;
            }
            let half = traffic.half_m.get(run.model).copied().unwrap_or(30.0);
            let keep: Vec<(Vec3, f32)> = clear_of
                .iter()
                .map(|&(c, hull)| (c, hull + half + CLEAR_M))
                .collect();
            let room = |q: Vec3| {
                clear_of
                    .iter()
                    .map(|&(c, hull)| q.distance(c) - hull - half)
                    .fold(f32::MAX, f32::min)
            };
            let shown_now = fade < 1.0;
            if trace && shown_now {
                least_before = least_before.min(room(p));
            }
            let p = make_way(p, forward, &keep);
            if trace && shown_now {
                least_after = least_after.min(room(p));
            }
            let turn = ship_turn(p, forward);
            let up = turn * Vec3::Y;
            // Near the eye the ship's mesh, past [`MESH_M`] its sprite: the
            // hand-over runs over a fixed time from the moment it crosses
            // (a band either side, so it never flickers on the line).
            let distance = p.distance(eye);
            let want = if all_meshes {
                true
            } else if flown.near[n] > 0.5 {
                distance < MESH_M * 1.1
            } else {
                distance < MESH_M * 0.9
            };
            let hand = dt / HANDOVER_S;
            flown.near[n] = (flown.near[n] + if want { hand } else { -hand }).clamp(0.0, 1.0);
            let near = flown.near[n];
            let mesh_fade = fade.max(1.0 - near);
            let shown = mesh_fade < 1.0;
            if let Ok(mut e) = world.get_entity_mut(ship) {
                if let Some(mut f) = e.get_mut::<Faded>() {
                    f.0 = mesh_fade;
                }
                if shown && let Some(mut t) = e.get_mut::<Transform>() {
                    t.translation = p;
                    t.rotation = turn;
                }
                if let Some(mut v) = e.get_mut::<Visibility>() {
                    let want = if shown {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    v.set_if_neq(want);
                }
            }
            // its sprite: a running light at night, a glint by day, held at a
            // pixel or two, as the mesh hands over to it
            let night = up.dot(sun) < 0.05;
            let px = if night { BEACON_PX } else { GLINT_PX };
            let size = px * pixel * distance * (1.0 - fade) * (1.0 - near);
            let sprite = fade < 1.0 && near < 1.0;
            if night != flown.lit[n] {
                flown.lit[n] = night;
                if let Ok(mut e) = world.get_entity_mut(beacon) {
                    e.insert(MeshMaterial3d(if night {
                        light.clone()
                    } else {
                        glint.clone()
                    }));
                }
            }
            if let Ok(mut e) = world.get_entity_mut(beacon) {
                if sprite && let Some(mut t) = e.get_mut::<Transform>() {
                    t.translation = p;
                    t.rotation = eye_turn;
                    t.scale = Vec3::splat(size.max(0.01));
                }
                if let Some(mut v) = e.get_mut::<Visibility>() {
                    let want = if sprite {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    v.set_if_neq(want);
                }
            }
        }
    }
    if trace && least_before < f32::MAX {
        info!("TRAFFIC_CLEAR least room {least_before:.1} m as laid, {least_after:.1} m made way");
    }
    for key in gone {
        if let Some(flown) = traffic.flown.remove(&key) {
            for e in flown.ships.into_iter().chain(flown.beacons) {
                if let Ok(e) = world.get_entity_mut(e) {
                    e.despawn();
                }
            }
        }
    }
    world.insert_resource(traffic);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec3;

    /// Design 52 round 2 (the owner: "clipping through space ship"): over a
    /// descent like the cutscene's (the saucer coming down from 2 km to its
    /// 78 m over the avenue and flying along it, the camera behind and over
    /// it), the avenue's ships at their heights and the grid's crossing it
    /// keep their hulls at least [`CLEAR_M`] from the saucer's hull and from
    /// the camera at every frame once they make way; as laid, some pass
    /// straight through. And a ship far off is where its lane puts it.
    #[test]
    fn no_ship_passes_through_the_saucer_or_the_camera() {
        let radius = 9_600.0_f32;
        let up = Vec3::Y;
        let along = Vec3::X;
        let ground = 20.0;
        let hull = 4.52;
        let half = 30.0; // the liner, the longest
        let (mut least_laid, mut least_made) = (f32::MAX, f32::MAX);
        for frame in 0..60 * 30 {
            let t = frame as f32 / 60.0;
            // down for 10 s, then along the avenue at 18 m/s
            let height = if t < 10.0 {
                78.0 + (2_000.0 - 78.0) * (1.0 - t / 10.0).powi(2)
            } else {
                78.0
            };
            let run = 18.0 * (t - 10.0).max(0.0);
            let saucer = up * (radius + ground + height) + along * run;
            let camera = saucer - along * 40.0 + up * 25.0;
            let keep_of = |c: Vec3, r: f32| (c, r + half + CLEAR_M);
            let keep = [keep_of(saucer, hull), keep_of(camera, 0.0)];
            // the avenue's three lanes (across, height, speed) both ways,
            // and a grid lane crossing it at 150 m
            let mut ships = Vec::new();
            for (k, (across, h, speed)) in [
                (-18.0_f32, 40.0_f32, 30.0_f32),
                (16.0, 150.0, 42.0),
                (-4.0, 180.0, 55.0),
            ]
            .into_iter()
            .enumerate()
            {
                for i in 0..5 {
                    let dir = if (k + i) % 2 == 0 { 1.0 } else { -1.0 };
                    let x = ((i as f32 * 97.0 + dir * speed * t) % 800.0) - 400.0;
                    ships.push((
                        up * (radius + ground + h) + along * x + Vec3::Z * across,
                        along * dir,
                    ));
                }
            }
            for i in 0..4 {
                let z = ((i as f32 * 211.0 + 45.0 * t) % 900.0) - 450.0;
                ships.push((
                    up * (radius + ground + 150.0) + Vec3::Z * z + along * 5.0,
                    Vec3::Z,
                ));
            }
            for (p, heading) in ships {
                let room =
                    |q: Vec3| (q.distance(saucer) - hull - half).min(q.distance(camera) - half);
                least_laid = least_laid.min(room(p));
                let made = make_way(p, heading, &keep);
                least_made = least_made.min(room(made));
                // only near the two does a ship move
                if p.distance(saucer).min(p.distance(camera)) > 2.0 * (hull + half + CLEAR_M) + 1.0
                {
                    assert_eq!(made, p);
                }
            }
        }
        assert!(
            least_laid < 0.0,
            "as laid, a ship passes through: {least_laid}"
        );
        assert!(
            least_made >= CLEAR_M - 0.01,
            "made way, the least room {least_made} m"
        );
    }

    /// Making way is continuous: a ship crossing a keep's edge moves by
    /// nothing there, and passing it, even dead on, never jumps.
    #[test]
    fn making_way_never_jumps() {
        let c = Vec3::new(0.0, 9_700.0, 0.0);
        let r = 64.0;
        for (y, z) in [(3.0, 1.0), (0.0, 0.0), (-40.0, 20.0)] {
            let mut last: Option<Vec3> = None;
            for i in 0..=4_000 {
                let p = c + Vec3::new(-200.0 + i as f32 * 0.1, y, z);
                let q = make_way(p, Vec3::X, &[(c, r)]);
                assert!(q.distance(c) >= r - 1e-3);
                if let Some(l) = last {
                    // a 0.1 m step moves it at most a few times that
                    assert!(q.distance(l) < 0.5, "a jump at {i}: {}", q.distance(l));
                }
                last = Some(q);
            }
        }
    }

    /// At a world's arrival the cutscene's camera jumps 20,000 km in a
    /// frame; until propagation its `GlobalTransform` is last frame's. The
    /// traffic's viewer reads where the camera is placed this frame, so a
    /// sprite held at a pixel or two is sized for the camera that draws it
    /// (design 43: sized for the old one, each was kilometres across).
    #[test]
    fn the_traffic_sees_the_camera_where_it_is_this_frame() {
        let mut world = World::new();
        world.insert_resource(PlanetRenderFrame {
            center: DVec3::new(-52_992.0, -2_432.0, 2_176.0),
            origin: DVec3::ZERO,
        });
        let was = Vec3::new(19_769_360.0, 2_783_616.0, 1_193_240.0);
        let now = Vec3::new(21.1, 15.2, 50.4);
        let turn = Quat::from_rotation_y(1.1);
        world.spawn((
            Camera::default(),
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection::default()),
            Transform::from_translation(now).with_rotation(turn),
            GlobalTransform::from_translation(was),
        ));
        let (eye, eye_turn, pixel) = viewer(&mut world).expect("a camera");
        let centre = world.resource::<PlanetRenderFrame>().center;
        let expected = (now.as_dvec3() - centre).as_vec3();
        assert!(eye.distance(expected) < 1e-2, "eye {eye} want {expected}");
        assert!(eye_turn.angle_between(turn) < 1e-5);
        // a sprite two pixels across at the city about 53 km off is tens of
        // metres, not the kilometres last frame's camera would give
        let size = 2.0 * pixel * eye.length();
        assert!(size < 200.0, "{size} m");
    }

    /// Every ship flies level (design 45, the owner: "these floating
    /// spaceships should be aligned with the planet surface"): its up the
    /// planet's up at its place, its nose its heading's level part, and a
    /// unit turn (the mirrored matrix gave 3 to 177 degrees off up).
    #[test]
    fn traffic_flies_level() {
        let mut worst = (0.0_f32, 0.0_f32);
        for a in 0..40 {
            for b in 0..12 {
                let up =
                    Quat::from_euler(EulerRot::YXZ, a as f32 * 0.37, b as f32 * 0.29 - 1.5, 0.0)
                        * Vec3::Y;
                let place = up * (9_600.0 + 40.0 * b as f32);
                let level = Quat::from_axis_angle(up, (a * 12 + b) as f32 * 0.7)
                    * up.any_orthonormal_vector();
                // some headings with a vertical part, as a chord or a leg's end has
                let heading = (level + up * (b as f32 - 6.0) * 0.02).normalize();
                let turn = ship_turn(place, heading);
                assert!((turn.length() - 1.0).abs() < 1e-5, "{turn}");
                let tilt = (turn * Vec3::Y).angle_between(up).to_degrees();
                let nose = (turn * Vec3::X).angle_between(level).to_degrees();
                worst = (worst.0.max(tilt), worst.1.max(nose));
                // and its +z is nose x up: no mirror
                let z = (turn * Vec3::X).cross(turn * Vec3::Y);
                assert!((turn * Vec3::Z).distance(z) < 1e-4);
            }
        }
        assert!(worst.0 < 0.05, "up off by {} degrees", worst.0);
        assert!(worst.1 < 0.05, "nose off level by {} degrees", worst.1);
        // straight up or down a shaft, a heading along up: still level
        let turn = ship_turn(Vec3::new(0.0, 9_700.0, 0.0), Vec3::Y);
        assert!((turn * Vec3::Y).angle_between(Vec3::Y).to_degrees() < 0.01);
    }
}
