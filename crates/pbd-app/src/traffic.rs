//! Metropoline's traffic (`intro-cutscene` design 29; the owner: "I want
//! other random low poly spaceships (not flying saucers) to be transiting
//! around the planet like a proper city planet"): the baked ships of
//! `metropoline_ships.glb` flying lanes over the city while the live
//! planet's generator is an ecumenopolis.
//!
//! A lane starts at a point of a coarse lattice over the lots and runs a
//! great circle from it at its own heading, at one of three heights: low,
//! over hab districts and between the towers that stand round them
//! (kept over the tallest building any lot under it may carry, and clear of
//! every spire's lot); high, over every spire; or climbing from over the
//! city to 6 km, an orbit-to-ground lane. Its ships run it at their own
//! speeds, each a pure function of the seed and the clock, so nothing is
//! remembered from frame to frame and nothing is saved.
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
/// The running light's least size, pixels, and how near a ship it shows
/// from, m.
const BEACON_PX: f32 = 2.2;
const BEACON_FROM_M: f32 = 0.0;
/// The climbing lanes' top, m over the radius.
const CLIMB_TOP_M: f32 = 6_000.0;
/// How far a low lane keeps from a spire's lot, m.
const SPIRE_CLEAR_M: f32 = 45.0;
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
    #[allow(dead_code)]
    length_m: f32,
}

/// A lane's height.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tier {
    Low,
    High,
    Climb,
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

/// A lane: where it starts (a unit direction), its heading there (a unit
/// tangent), its length along the ground, its height over the radius at
/// its start, and its ships.
#[derive(Clone, Debug)]
struct Lane {
    tier: Tier,
    start: Vec3,
    heading: Vec3,
    length_m: f32,
    base_m: f32,
    runs: Vec<Run>,
}

impl Lane {
    /// Where along it `s` metres from its start is (planet-local, m), and
    /// its forward.
    fn at(&self, s: f32, radius: f32) -> (Vec3, Vec3) {
        let r0 = radius + self.base_m;
        let a = s / r0;
        let dir = self.start * a.cos() + self.heading * a.sin();
        let along = (-self.start * a.sin() + self.heading * a.cos()).normalize();
        let (h, dh) = match self.tier {
            Tier::Climb => {
                let f = (s / self.length_m).clamp(0.0, 1.0);
                let top = CLIMB_TOP_M - self.base_m;
                (self.base_m + top * f * f, 2.0 * top * f / self.length_m)
            }
            _ => (self.base_m, 0.0),
        };
        let p = dir * (radius + h);
        (p, (along + dir * dh).normalize())
    }
}

/// The lanes from one lattice point (none, or one), from the world's seed.
fn lane_from(
    world: u32,
    key: (u8, u32, u32),
    start: Vec3,
    cfg: &pbd_core::planet_gen::TerrainConfig,
    eco: &ecumenopolis::Ecumenopolis,
    spires: &[Vec3],
    models: usize,
) -> Option<Lane> {
    let word = hash(world ^ u32::from(key.0) << 26 ^ key.1 << 13 ^ key.2);
    let r = |k: u32| roll(word, k);
    let tier = match r(1) {
        x if x < 0.55 => Tier::Low,
        x if x < 0.75 => Tier::High,
        x if x < 0.83 => Tier::Climb,
        _ => return None,
    };
    let radius = cfg.radius_m;
    let (north, east) = pbd_core::geo::north_east(start);
    let turn = r(2) * std::f32::consts::TAU;
    let heading = (east * turn.cos() + north * turn.sin()).normalize();
    let length_m = match tier {
        Tier::Low => 500.0 + 400.0 * r(3),
        Tier::High => 3_000.0 + 2_000.0 * r(3),
        Tier::Climb => 4_000.0 + 2_000.0 * r(3),
    };
    // over the ground and what stands on it, all along
    let probe = Lane {
        tier: Tier::High,
        start,
        heading,
        length_m,
        base_m: 0.0,
        runs: Vec::new(),
    };
    let n = (length_m / 100.0).ceil() as usize;
    let (mut ground, mut tallest) = (f32::MIN, 0.0_f32);
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let s = length_m * i as f32 / n as f32;
        let d = probe.at(s, radius).0.normalize();
        ground = ground.max(ecumenopolis::ground_m(cfg, d).max(cfg.sea_level_m));
        tallest = tallest.max(ecumenopolis::tallest_m(eco, cfg, d));
        points.push(d);
    }
    let base_m = match tier {
        Tier::Low => {
            // between the towers: over what stands under it, clear of every spire
            let near_spire = spires.iter().any(|sp| {
                points
                    .iter()
                    .any(|p| pbd_core::sites::arc_m(*p, *sp, radius) < SPIRE_CLEAR_M)
            });
            if near_spire {
                return None;
            }
            ground + tallest + 25.0 + 30.0 * r(4)
        }
        // over the spires' needles (318 m)
        Tier::High => ground + 340.0 + 90.0 * r(4),
        Tier::Climb => ground + 340.0,
    };
    let (count, speed) = match tier {
        Tier::Low => (2, (28.0, 18.0)),
        Tier::High => (2, (60.0, 50.0)),
        Tier::Climb => (1 + u32::from(r(5) < 0.5), (140.0, 120.0)),
    };
    let runs = (0..count)
        .map(|k| {
            let w = hash(word ^ (k + 1).wrapping_mul(0x9e37_79b9));
            Run {
                model: (roll(w, 1) * models as f32) as usize % models.max(1),
                speed_m_s: speed.0 + speed.1 * roll(w, 2),
                phase: f64::from(roll(w, 3)),
                reverse: roll(w, 4) < 0.5,
            }
        })
        .collect();
    Some(Lane {
        tier,
        start,
        heading,
        length_m,
        base_m,
        runs,
    })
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
    beacon: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    flown: BTreeMap<Key, Flown>,
    /// The lanes in reach, nearest first, last looked.
    wanted: Vec<(Key, Vec3)>,
    laying: Option<Task<Vec<Laid>>>,
    /// Keys looked at with no lane, so they are not laid again.
    empty: std::collections::BTreeSet<Key>,
    since: f32,
}

fn viewer(world: &mut World) -> Option<(Vec3, Quat, f32)> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras =
        world.query_filtered::<(&Camera, &GlobalTransform, &Projection), With<Camera3d>>();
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
        (at.translation().as_dvec3() - centre).as_vec3(),
        at.rotation(),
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
    world.resource_mut::<Traffic>().beacon = Some((quad, light));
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
/// ecumenopolis.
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
                    let spire_level = level + LANE_LEVELS - eco.spire_levels;
                    let mut lattice = Lattice::default();
                    todo.into_iter()
                        .map(|(key, start)| {
                            // the spires near: the candidate lots, those that carry one
                            let spires: Vec<Vec3> = lattice
                                .cells_in_band(spire_level, start, 0.0, 2_600.0 / cfg.radius_m)
                                .into_iter()
                                .filter_map(|c| {
                                    let p = c.point;
                                    let shift = eco.spire_levels;
                                    let lot = pbd_core::cell_key::canonical(
                                        pbd_core::cell_key::Address {
                                            face: p.face,
                                            level: p.level + shift,
                                            i: p.i << shift,
                                            j: p.j << shift,
                                        },
                                    );
                                    ecumenopolis::spire(&eco, cfg.seed, lot)
                                        .map(|_| c.cell.direction)
                                })
                                .collect();
                            (
                                key,
                                lane_from(world_word, key, start, &cfg, &eco, &spires, models),
                            )
                        })
                        .collect()
                }));
            }
        }
    }
    let (quad, light) = world.resource::<Traffic>().beacon.clone().expect("loaded");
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
            let heading = (along - start * along.dot(start)).normalize();
            let length_m = a.angle_between(b) * radius;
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
                Some(Lane {
                    tier: Tier::Low,
                    start,
                    heading,
                    length_m,
                    base_m: ground + height,
                    runs,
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
        for ((run, &ship), &beacon) in flown.lane.runs.iter().zip(&flown.ships).zip(&flown.beacons)
        {
            let total = f64::from(flown.lane.length_m / run.speed_m_s);
            let u = (run.phase + now / total).rem_euclid(1.0);
            let (t_in, t_out) = (u * total, (1.0 - u) * total);
            let ends = 1.0 - (t_in.min(t_out) / END_S).min(1.0);
            let fade = flown.gone.max(ends as f32);
            let s = if run.reverse { 1.0 - u } else { u } as f32 * flown.lane.length_m;
            let (p, mut forward) = flown.lane.at(s, radius);
            if run.reverse {
                forward = -forward;
            }
            let up = p.normalize();
            let side = forward.cross(up).normalize_or(Vec3::Z);
            let up = side.cross(forward);
            // the model's forward is +x, its up +y
            let turn = Quat::from_mat3(&Mat3::from_cols(forward, up, -side));
            let shown = fade < 1.0;
            if let Ok(mut e) = world.get_entity_mut(ship) {
                if let Some(mut f) = e.get_mut::<Faded>() {
                    f.0 = fade;
                }
                if let Some(mut t) = e.get_mut::<Transform>() {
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
            // its running light: at night, past the near city, a pixel or two
            let distance = p.distance(eye);
            let night = up.dot(sun) < 0.05;
            let size = BEACON_PX * pixel * distance * (1.0 - fade);
            let lit = shown && night && distance > BEACON_FROM_M;
            if let Ok(mut e) = world.get_entity_mut(beacon) {
                if let Some(mut t) = e.get_mut::<Transform>() {
                    t.translation = p;
                    t.rotation = eye_turn;
                    t.scale = Vec3::splat(size.max(0.01));
                }
                if let Some(mut v) = e.get_mut::<Visibility>() {
                    let want = if lit {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    v.set_if_neq(want);
                }
            }
        }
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
