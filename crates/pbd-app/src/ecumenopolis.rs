//! An ecumenopolis drawn (`intro-cutscene` design 23y, Metropoline the
//! ecumenopolis): the buildings, lamps and skyways `pbd_core::ecumenopolis`
//! lays on every lot, while the live planet's generator has one.
//!
//! The city is drawn in chunks: a chunk is the lots whose nearest point of
//! a coarse lattice level (`CHUNK_LEVELS` over the lots') is its centre.
//! Within [`SHOWN_M`] of the eye a chunk is laid on a thread and its
//! buildings merged, from the baked `metropoline_props.glb`, into one mesh
//! per texture, so the city costs a few draws a chunk and no entity a
//! building. A chunk fades in and out through the terrain's screen-door
//! (`Faded`); every chunk goes on a switch of world. Lit as the terrain is,
//! its windows burning at night (`GlowsAtNight`). Nothing here is saved.

use crate::field_light::{CrossFaded, Faded, GlowsAtNight, LitByField, LitLikeTerrain};
use crate::models::BakeMesh;
use crate::planet::lattice::Lattice;
use crate::planet::{PlanetRenderFrame, generator_version, planet_radius, terrain_config};
use crate::towns::TownRoot;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_core::ecumenopolis::{self, Building, LotIn, PROTOTYPES};
use std::collections::BTreeMap;
use std::sync::Arc;

const PROPS: &[u8] = include_bytes!("../../../assets/models/props/metropoline_props.glb");
const PROPS_RON: &str = include_str!("../../../assets/models/props/metropoline_props.ron");

/// How far from the eye a chunk stands, m, and the margin past it before
/// it goes.
pub const SHOWN_M: f32 = 1_800.0;
/// The far city (design 28): past [`SHOWN_M`] each chunk's buildings stand
/// as one merged mesh of their silhouettes (the bake's sections on a
/// six-sided footprint, in its textures at its UVs; design 50), every
/// building the near tier lays, out to here, m.
pub const FAR_M: f32 = 6_000.0;
/// Far chunks laid on threads at once.
const FAR_IN_FLIGHT: usize = 12;
const MARGIN_M: f32 = 250.0;
/// A chunk is a point this many levels over the lots' (5 on 4004: about
/// 362 m apart, some 256 lots).
const CHUNK_LEVELS: u8 = 4;
const FADE_S: f32 = 0.8;
const LOOK_S: f32 = 0.25;
/// Chunks laid on threads at once.
const IN_FLIGHT: usize = 6;
/// The cell the buildings are baked on, m.
const BAKED_CELL_M: f32 = 2.833;
/// The far city at night, drawn by the terrain pass past the chunks
/// (`city_night_field`): its brightness, its points' spacing, m, and the
/// distance from the eye it is gone within, m.
pub const FAR_FIELD: [f32; 3] = [0.035, 6.0, SHOWN_M * 0.75];
/// How brightly the lit windows burn at night (the `_glow` maps' gain), on
/// every tier alike (`intro-cutscene` design 39).
const GLOW: f32 = 0.7;

#[derive(serde::Deserialize)]
struct PropRow {
    model: String,
    part: String,
    texture: String,
    #[allow(dead_code)]
    height_m: f32,
}

/// The baked parts of each building, lamp and skyway: (mesh, texture).
type Parts = BTreeMap<String, Vec<(BakeMesh, String)>>;

fn read_parts() -> Result<Parts, String> {
    let rows: Vec<PropRow> = ron::from_str(PROPS_RON).map_err(|e| e.to_string())?;
    let meshes = crate::models::read_glb(PROPS)?;
    let mut parts = Parts::new();
    for row in rows {
        let mesh = meshes
            .iter()
            .find(|m| m.name == row.model)
            .cloned()
            .ok_or_else(|| format!("no mesh {}", row.model))?;
        parts.entry(row.part).or_default().push((mesh, row.texture));
    }
    Ok(parts)
}

/// One chunk's merged geometry, a buffer per texture, its vertices about
/// the chunk's centre.
#[derive(Default)]
struct Buf {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

struct Cut {
    centre: Vec3,
    bufs: BTreeMap<String, Buf>,
    buildings: usize,
    took_ms: u128,
    /// A spire's lot, if the chunk has one (its plaza is a street view).
    spire: Option<Vec3>,
}

#[derive(Component)]
pub struct ChunkRoot {
    leaving: bool,
    /// In a near and far hand-over ([`Swap`]): its fade is the swap's.
    swapping: bool,
}

/// A chunk's near and far meshes handing over in one place (design 29: the
/// owner's "buildings popping in and out"): the coming one and the leaving
/// one drawn through the same screen-door mask, complementary
/// ([`CrossFaded`]), so together they draw every pixel once. It starts when
/// the coming one is laid and runs over [`FADE_S`]; then the leaving one
/// goes. A fade is a moment in time, never a band of distance.
struct Swap {
    coming: Entity,
    leaving: Entity,
    share: f32,
}

type Key = (u8, u32, u32);

/// An avenue kept clear of buildings, for the intro cutscene's run over the
/// city (design 23y): its two ends (unit directions in the planet frame)
/// and its half width, m. Lamps and paving stay; no building's cluster or
/// skyway stands in it. Derived, never saved; `None` outside the cutscene.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Avenue(pub Option<(Vec3, Vec3, f32)>);

impl Avenue {
    /// How far a point (planet frame, m) is from the avenue's line, m.
    fn distance(a: Vec3, b: Vec3, radius: f32, p: Vec3) -> f32 {
        let (a, b) = (a * radius, b * radius);
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let q = a + ab * t;
        // along the ground: the height off the line's chord taken out
        let up = q.normalize_or(Vec3::Y);
        let d = p - q;
        (d - up * d.dot(up)).length()
    }
}

/// What is standing and being laid.
#[derive(Resource, Default)]
pub struct City {
    generator: Option<u32>,
    avenue: Avenue,
    lattice: Option<Lattice>,
    parts: Option<Arc<Parts>>,
    /// A texture's one material, shared by the near and the far tiers.
    materials: BTreeMap<String, Handle<StandardMaterial>>,
    shown: BTreeMap<Key, Entity>,
    cutting: Vec<(Key, Task<Option<Cut>>)>,
    /// The far city's chunks standing and being laid (design 28).
    far_shown: BTreeMap<Key, Entity>,
    far_cutting: Vec<(Key, Task<Option<Cut>>)>,
    /// What is wanted, nearest first, worked out every [`LOOK_S`] and laid
    /// as threads come free: near or far, its key, centre and neighbours.
    queue: Vec<(bool, Key, Vec3, Vec<Vec3>)>,
    since: f32,
    /// The near and far hand-overs running.
    swaps: Vec<Swap>,
    /// Near chunks out of reach kept standing until their far silhouettes
    /// are laid to take over from them.
    out: std::collections::BTreeSet<Key>,
}

fn canonical(p: crate::planet::lattice::LatticePoint) -> pbd_core::cell_key::Address {
    pbd_core::cell_key::canonical(p.into())
}

fn key_of(a: pbd_core::cell_key::Address) -> Key {
    (a.face, a.i, a.j)
}

/// Lay one chunk and merge it: the lots near its centre, those nearer it
/// than any neighbouring chunk's centre kept.
fn cut_chunk(
    centre: Vec3,
    others: Vec<Vec3>,
    reach: f32,
    parts: &Parts,
    avenue: Avenue,
    far: bool,
) -> Option<Cut> {
    let started = std::time::Instant::now();
    let cfg = terrain_config();
    let eco = cfg.ecumenopolis?;
    let radius = cfg.radius_m;
    let level = cfg.finest_level - eco.lot_levels;
    let lot_step = 1.2087 / (1u32 << level) as f32;
    let cells = Lattice::default().cells_in_band(level, centre, 0.0, reach + 3.0 * lot_step);
    let lots: Vec<LotIn> = cells
        .iter()
        .map(|c| LotIn {
            address: canonical(c.point),
            direction: c.cell.direction,
            neighbours: c
                .cell
                .neighbors
                .iter()
                .zip(&c.neighbor_directions)
                .map(|(&n, &d)| ((n != usize::MAX).then_some(n), d))
                .collect(),
        })
        .collect();
    let mine = |d: Vec3| {
        let own = d.dot(centre);
        others.iter().all(|o| {
            let theirs = d.dot(*o);
            own > theirs + 1e-9
                || ((own - theirs).abs() <= 1e-9 && centre.to_array() < o.to_array())
        })
    };
    let keep: Vec<bool> = lots
        .iter()
        .map(|l| l.direction.dot(centre) > (reach + lot_step).cos() && mine(l.direction))
        .collect();
    let mut laid = ecumenopolis::lay(&eco, cfg, &lots, |i| keep[i]);
    if let Avenue(Some((a, b, half))) = avenue {
        let clear = |x: &Building| {
            let reach = (PROTOTYPES[x.proto].k as f32 + 0.5) * x.cell_m;
            Avenue::distance(a, b, radius, x.direction * radius) > half + reach
        };
        laid.buildings.retain(clear);
        laid.skyways.retain(|w| clear(&w.from) && clear(&w.to));
    }
    let origin = centre.as_dvec3() * radius as f64;
    let mut bufs: BTreeMap<String, Buf> = BTreeMap::new();
    let mut put = |part: &str, rot: Quat, scale: Vec3, at: Vec3| {
        let Some(meshes) = parts.get(part) else {
            return;
        };
        for (mesh, texture) in meshes {
            let buf = bufs.entry(texture.clone()).or_default();
            let first = buf.positions.len() as u32;
            for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
                buf.positions
                    .push((rot * (Vec3::from(*p) * scale) + at).to_array());
                buf.normals.push(
                    (rot * (Vec3::from(*n) / scale))
                        .normalize_or(Vec3::Y)
                        .to_array(),
                );
            }
            buf.uvs.extend_from_slice(&mesh.uvs);
            buf.indices.extend(mesh.indices.iter().map(|i| i + first));
        }
    };
    // A point over the radius, about the chunk's centre (f64 before the
    // cast: the chunk is small, the planet is not).
    let local = |d: Vec3, height_m: f32| -> Vec3 {
        (d.as_dvec3() * (radius + height_m) as f64 - origin).as_vec3()
    };
    let stand = |up: Vec3, x: Vec3| {
        let z = x.cross(up).normalize();
        Quat::from_mat3(&Mat3::from_cols(x, up, z))
    };
    if far {
        // The far city: every building's silhouette, no lamps, no skyways
        // (design 50: the same buildings the near tier lays, flats too).
        let mut roofs = Buf::default();
        for b in &laid.buildings {
            let proto = PROTOTYPES[b.proto];
            let rot = stand(b.direction, b.axis);
            let at = local(b.direction, b.base_m);
            far_silhouette(&mut bufs, &mut roofs, proto, b, rot, at);
        }
        bufs.insert("metro_roof".to_string(), roofs);
        return Some(Cut {
            centre,
            bufs,
            buildings: laid.buildings.len(),
            spire: None,
            took_ms: started.elapsed().as_millis(),
        });
    }
    for b in &laid.buildings {
        let s = b.cell_m / BAKED_CELL_M;
        put(
            PROTOTYPES[b.proto].name,
            stand(b.direction, b.axis),
            Vec3::new(s, 1.0, s),
            local(b.direction, b.base_m),
        );
    }
    for lamp in &laid.lamps {
        let x = (Vec3::X - lamp.direction * lamp.direction.x).normalize_or(Vec3::Z);
        put(
            "lamp",
            stand(lamp.direction, x),
            Vec3::ONE,
            local(lamp.direction, lamp.base_m),
        );
    }
    for way in &laid.skyways {
        let wall = |b: &Building| {
            let p = PROTOTYPES[b.proto];
            (p.k as f32 + 0.5) * b.cell_m * 0.86 - 0.4
        };
        let a = local(way.from.direction, way.height_m);
        let b = local(way.to.direction, way.height_m);
        let along = (b - a).normalize();
        let (start, end) = (a + along * wall(&way.from), b - along * wall(&way.to));
        let length = (end - start).dot(along);
        if length < 0.5 {
            continue;
        }
        let mid = ((way.from.direction + way.to.direction) * 0.5).normalize();
        let up = (mid - along * mid.dot(along)).normalize();
        let x = up.cross(along).normalize();
        put(
            "skyway",
            Quat::from_mat3(&Mat3::from_cols(x, up, along)),
            Vec3::new(1.0, 1.0, length),
            start,
        );
    }
    Some(Cut {
        centre,
        bufs,
        buildings: laid.buildings.len(),
        spire: laid
            .buildings
            .iter()
            .find(|b| PROTOTYPES[b.proto].kind == ecumenopolis::Kind::Spire)
            .map(|b| b.direction),
        took_ms: started.elapsed().as_millis(),
    })
}

/// A wall texture's repeat across and up, m (`metropoline_city_art.py`:
/// four storeys across, eight up).
const WALL_REPEAT_M: [f32; 2] = [12.0, 24.0];

/// One band of a far silhouette's walls, as `tools/art/metropoline_props.py`
/// lays its sections: from `from_m` at scale `s0` to `to_m` at `s1`, in
/// `texture`, every `every`th face in the fin (0 none).
#[derive(Clone, Copy, Debug)]
struct Band {
    from_m: f32,
    to_m: f32,
    s0: f32,
    s1: f32,
    texture: &'static str,
    every: usize,
}

/// The bake's plinth: how far its podium reaches under the foot, m.
const PLINTH_M: f32 = 24.0;
/// The spire's needle over its roof in the bake, m (its prototype's height
/// is the needle's foot).
const NEEDLE_M: f32 = 36.0;

/// A storey's height, rounded as the bake rounds a spire's setbacks.
fn storeys(y: f32) -> f32 {
    (y / 3.0).round() * 3.0
}

/// A building's sections, as the bake lays them (`metropoline_props.py`'s
/// `hab`, `tower` and `spire`): the far tier stands on the same bands, at
/// the same heights and scales, in the same textures (design 50). The
/// podium's foot is the building's own drop here, not the bake's plinth.
fn sections(proto: ecumenopolis::Prototype, drop_m: f32) -> Vec<Band> {
    let h = proto.height_m;
    let foot = -drop_m.min(PLINTH_M);
    let band =
        |from_m: f32, to_m: f32, s0: f32, s1: f32, texture: &'static str, every: usize| Band {
            from_m,
            to_m,
            s0,
            s1,
            texture,
            every,
        };
    match proto.kind {
        ecumenopolis::Kind::Hab => vec![
            band(foot, 3.0, 1.0, 1.0, "metro_podium", 0),
            band(3.0, h, 1.0, 1.0, "metro_hab", 6),
        ],
        ecumenopolis::Kind::Tower => vec![
            band(foot, 3.0, 1.0, 1.0, "metro_podium", 0),
            band(3.0, h - 6.0, 0.92, 0.86, "metro_glass", 2),
            band(h - 6.0, h, 0.84, 0.84, "metro_crown", 0),
        ],
        ecumenopolis::Kind::Spire => {
            let a = storeys(h * 0.55);
            let b = storeys(h * 0.88);
            vec![
                band(foot, 6.0, 1.0, 1.0, "metro_podium", 0),
                band(6.0, a, 0.86, 0.8, "metro_glass", 3),
                band(a, a + 6.0, 0.8, 0.64, "metro_glass", 0),
                band(a + 6.0, b, 0.64, 0.58, "metro_glass", 3),
                band(b, b + 9.0, 0.58, 0.58, "metro_crown", 0),
                band(b + 9.0, h, 0.58, 0.12, "metro_fin", 0),
            ]
        }
    }
}

/// A building's far silhouette into `bufs` (each texture's) and `roofs`
/// (design 50): the bake's sections ([`sections`]) on a six-sided footprint
/// as wide as its cluster, each band's faces in the bake's texture with its
/// fin faces, a deck ledge where a band steps in, a spire's fin needle, and
/// the bake's UVs: u in metres run on round the outline at the band's mean
/// scale, v `-y / 24` from the foot, so its storeys, bays and lit windows
/// land where the near building's do. The same textures as the near tier,
/// at the same scale, through the same material; only its footprint is
/// simpler.
fn far_silhouette(
    bufs: &mut BTreeMap<String, Buf>,
    roofs: &mut Buf,
    proto: ecumenopolis::Prototype,
    b: &Building,
    rot: Quat,
    at: Vec3,
) {
    let r = (proto.k as f32 + 0.5) * b.cell_m * 0.86;
    const SIDES: usize = 6;
    let corner = |i: usize, s: f32, y: f32| {
        let a = std::f32::consts::TAU * (i % SIDES) as f32 / SIDES as f32;
        rot * Vec3::new(a.cos() * r * s, y, a.sin() * r * s) + at
    };
    let edge_m = r * 2.0 * (std::f32::consts::PI / SIDES as f32).sin();
    let up = rot * Vec3::Y;
    // a level ring between scales `outer` and `inner` (0: a cap to the
    // centre) at `y`, facing up, as the bake's `ring_face`
    let ring = |buf: &mut Buf, y: f32, outer: f32, inner: f32| {
        let first = buf.positions.len() as u32;
        for s in [outer, inner.max(0.0)] {
            for i in 0..SIDES {
                let p = corner(i, s, y);
                buf.positions.push(p.to_array());
                buf.normals.push(up.to_array());
                let q = rot.inverse() * (p - at);
                buf.uvs.push([q.x / 3.0, q.z / 3.0]);
            }
        }
        let k = SIDES as u32;
        for i in 0..k {
            let j = (i + 1) % k;
            buf.indices.extend([
                first + i,
                first + k + j,
                first + j,
                first + i,
                first + k + i,
                first + k + j,
            ]);
        }
    };
    let bands = sections(proto, b.drop_m);
    let mut last: Option<Band> = None;
    for band in &bands {
        if let Some(prev) = last
            && (prev.s1 - band.s0).abs() > 1e-6
        {
            ring(
                bufs.entry("metro_deck".to_string()).or_default(),
                band.from_m,
                prev.s1,
                band.s0,
            );
        }
        let (y0, y1, s0, s1) = (band.from_m, band.to_m, band.s0, band.s1);
        let face_m = edge_m * (s0 + s1) * 0.5;
        for i in 0..SIDES {
            let texture = if band.every > 0 && i % band.every == 0 {
                "metro_fin"
            } else {
                band.texture
            };
            let walls = bufs.entry(texture.to_string()).or_default();
            let first = walls.positions.len() as u32;
            let quad = [
                corner(i, s0, y0),
                corner(i + 1, s0, y0),
                corner(i + 1, s1, y1),
                corner(i, s1, y1),
            ];
            let n = (quad[1] - quad[0])
                .cross(quad[3] - quad[0])
                .normalize_or(Vec3::Y);
            let (u0, u1) = (
                i as f32 * face_m / WALL_REPEAT_M[0],
                (i + 1) as f32 * face_m / WALL_REPEAT_M[0],
            );
            let v = |y: f32| -y / WALL_REPEAT_M[1];
            for (p, uv) in quad
                .iter()
                .zip([[u0, v(y0)], [u1, v(y0)], [u1, v(y1)], [u0, v(y1)]])
            {
                walls.positions.push(p.to_array());
                walls.normals.push((-n).to_array());
                walls.uvs.push(uv);
            }
            walls
                .indices
                .extend([first, first + 2, first + 1, first, first + 3, first + 2]);
        }
        last = Some(*band);
    }
    let Some(top) = last else {
        return;
    };
    // the roof, and a spire's needle: a fin cone over it
    ring(roofs, top.to_m, top.s1, 0.0);
    if proto.kind == ecumenopolis::Kind::Spire {
        let fin = bufs.entry("metro_fin".to_string()).or_default();
        let tip = at + up * (top.to_m + NEEDLE_M);
        for i in 0..SIDES {
            let first = fin.positions.len() as u32;
            let (a, c) = (corner(i, top.s1, top.to_m), corner(i + 1, top.s1, top.to_m));
            let n = (c - a).cross(tip - a).normalize_or(up);
            for (p, uv) in [(a, [0.0, 0.0]), (c, [0.25, 0.0]), (tip, [0.125, -1.5])] {
                fin.positions.push(p.to_array());
                fin.normals.push((-n).to_array());
                fin.uvs.push(uv);
            }
            fin.indices.extend([first, first + 2, first + 1]);
        }
    }
}

fn viewer(world: &mut World) -> Option<Vec3> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>();
    cameras
        .iter(world)
        .find(|(c, _)| c.is_active)
        .map(|(_, at)| (at.translation().as_dvec3() - centre).as_vec3())
}

/// What a texture's material is lit as: white albedo, and its windows at
/// [`GLOW`] (none on roofs and decks). The same on every tier, near or far
/// (`intro-cutscene` design 39, the owner: "I would rather all LODs just use
/// the same damn texture so they always have the same brightness"): only
/// real light (the sun, the field light, the haze) differs with distance.
fn look_of(texture: &str) -> (Color, Option<LinearRgba>) {
    let glows = !matches!(texture, "metro_roof" | "metro_deck");
    (
        Color::WHITE,
        glows.then(|| LinearRgba::rgb(GLOW, GLOW, GLOW)),
    )
}

/// A texture's one material, shared by the near chunks and the far
/// silhouettes: its albedo, and its `_glow` twin as the emissive the
/// field-lit pass burns at night ([`look_of`]).
fn material(world: &mut World, texture: &str) -> Handle<StandardMaterial> {
    if let Some(h) = world.resource::<City>().materials.get(texture) {
        return h.clone();
    }
    let (albedo, glow_gain) = look_of(texture);
    // with mip chains: nearest up close, averaged far off (design 28)
    let base = crate::mips::load(world, format!("textures/settlement/{texture}.png"));
    let glow = glow_gain
        .is_some()
        .then(|| crate::mips::load(world, format!("textures/settlement/{texture}_glow.png")));
    let handle = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: albedo,
            base_color_texture: Some(base),
            emissive: glow_gain.unwrap_or(LinearRgba::BLACK),
            emissive_texture: glow,
            perceptual_roughness: 0.9,
            ..default()
        });
    world
        .resource_mut::<City>()
        .materials
        .insert(texture.to_string(), handle.clone());
    handle
}

/// A chunk's meshes under one root, near or far alike: each texture's one
/// material ([`material`]), so a tower is drawn the same whichever tier it
/// is in (design 39).
fn spawn_chunk(world: &mut World, cut: Cut, swapping: bool) -> Entity {
    let frame = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let root = world
        .spawn((
            Name::new("City chunk"),
            ChunkRoot {
                leaving: false,
                swapping,
            },
            TownRoot,
            LitByField,
            LitLikeTerrain,
            GlowsAtNight,
            // a hand-over's fade is its meshes' own; else it fades in
            Faded(if swapping { 0.0 } else { 1.0 }),
            Transform::from_translation(frame),
            Visibility::default(),
        ))
        .id();
    let at = cut.centre * planet_radius();
    for (texture, buf) in cut.bufs {
        if buf.indices.is_empty() {
            continue;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, buf.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, buf.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, buf.uvs);
        mesh.insert_indices(Indices::U32(buf.indices));
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = material(world, &texture);
        let child = world
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(at),
            ))
            .id();
        world.entity_mut(root).add_child(child);
    }
    root
}

/// Keep the city round the eye while the live world is an ecumenopolis.
pub fn sync(world: &mut World) {
    if !world.contains_resource::<City>() {
        world.init_resource::<City>();
    }
    let dt = world.resource::<Time>().delta_secs();
    let generator = generator_version();
    let cfg = terrain_config();
    let avenue = world.get_resource::<Avenue>().copied().unwrap_or_default();
    if world.resource::<City>().generator != Some(generator)
        || world.resource::<City>().avenue != avenue
    {
        let mut city = world.resource_mut::<City>();
        city.generator = Some(generator);
        city.avenue = avenue;
        city.cutting.clear();
        city.shown.clear();
        city.far_cutting.clear();
        city.far_shown.clear();
        city.queue.clear();
        city.swaps.clear();
        city.out.clear();
        let mut roots = world.query_filtered::<Entity, With<ChunkRoot>>();
        let all: Vec<Entity> = roots.iter(world).collect();
        for e in all {
            world.entity_mut(e).despawn();
        }
    }
    let Some(eco) = cfg.ecumenopolis else {
        return;
    };
    // Fades.
    let step = dt / FADE_S;
    let mut roots = world.query::<(Entity, &ChunkRoot, &mut Faded)>();
    let mut gone = Vec::new();
    for (entity, root, mut faded) in roots.iter_mut(world) {
        if root.swapping {
            continue;
        }
        let goal = if root.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if root.leaving && faded.0 >= 1.0 {
            gone.push(entity);
        }
    }
    for e in gone {
        world.entity_mut(e).despawn();
    }
    // The hand-overs, over their fade time.
    let mut swaps = std::mem::take(&mut world.resource_mut::<City>().swaps);
    swaps.retain_mut(|swap| {
        swap.share = (swap.share + step).min(1.0);
        let whole = swap.share >= 1.0;
        for (root, coming) in [(swap.coming, true), (swap.leaving, false)] {
            let children: Vec<Entity> = world
                .get::<Children>(root)
                .map(|c| c.iter().collect())
                .unwrap_or_default();
            for child in children {
                let mut e = world.entity_mut(child);
                match (whole, coming) {
                    (true, true) => {
                        e.remove::<CrossFaded>();
                    }
                    (_, true) => {
                        e.insert(CrossFaded::Coming(swap.share));
                    }
                    (_, false) => {
                        e.insert(CrossFaded::Leaving(swap.share));
                    }
                }
            }
        }
        if whole {
            if let Some(mut r) = world.get_mut::<ChunkRoot>(swap.coming) {
                r.swapping = false;
            }
            if let Ok(e) = world.get_entity_mut(swap.leaving) {
                e.despawn();
            }
        }
        !whole
    });
    world.resource_mut::<City>().swaps = swaps;
    // Chunks laid, near and far.
    let mut done = Vec::new();
    {
        let mut city = world.resource_mut::<City>();
        for far in [false, true] {
            let cutting = if far {
                &mut city.far_cutting
            } else {
                &mut city.cutting
            };
            let mut i = 0;
            while i < cutting.len() {
                if let Some(cut) = block_on(future::poll_once(&mut cutting[i].1)) {
                    let (key, _) = cutting.swap_remove(i);
                    done.push((far, key, cut));
                } else {
                    i += 1;
                }
            }
        }
    }
    for (far, key, cut) in done {
        let Some(cut) = cut else {
            continue;
        };
        if !far {
            let meshes = cut.bufs.values().filter(|b| !b.indices.is_empty()).count();
            let spire = cut.spire.map(pbd_core::farms::degrees);
            info!(
                "CITY chunk {key:?}: {} buildings in {meshes} meshes, {} ms laying, {} standing; spire {spire:?}",
                cut.buildings,
                cut.took_ms,
                world.resource::<City>().shown.len() + 1
            );
        }
        // What it takes over from: a near chunk the far silhouettes of one
        // gone out of reach, or the far silhouettes a near chunk coming in.
        let over = {
            let mut city = world.resource_mut::<City>();
            if far {
                if city.shown.contains_key(&key) && !city.out.contains(&key) {
                    // back in reach before its silhouettes were laid: not wanted
                    continue;
                }
                city.out.remove(&key);
                city.shown.remove(&key)
            } else {
                city.far_shown.remove(&key)
            }
        };
        let root = spawn_chunk(world, cut, over.is_some());
        // MEASUREMENT (design 50): `PBD_CITY_TIER_ONLY=near|far` hides the
        // other tier, to see which draws what at the seam
        if let Ok(only) = std::env::var("PBD_CITY_TIER_ONLY")
            && (only == "near") == far
        {
            world.entity_mut(root).insert(Visibility::Hidden);
        }
        let mut city = world.resource_mut::<City>();
        if far {
            city.far_shown.insert(key, root);
        } else {
            city.shown.insert(key, root);
        }
        if let Some(leaving) = over {
            city.swaps.push(Swap {
                coming: root,
                leaving,
                share: 0.0,
            });
            if let Some(mut r) = world.get_mut::<ChunkRoot>(leaving) {
                r.swapping = true;
            }
        }
    }
    let radius = planet_radius();
    let level = cfg.finest_level - eco.lot_levels - CHUNK_LEVELS;
    let chunk_step = 1.2087 / (1u32 << level) as f32;
    let look = {
        let mut city = world.resource_mut::<City>();
        city.since += dt;
        let look = city.since >= LOOK_S;
        if look {
            city.since = 0.0;
        }
        look
    };
    if look && let Some(eye) = viewer(world) {
        let up = eye.normalize_or(Vec3::Y);
        // The chunks in reach, nearest first: their centres and neighbours.
        let reach = (FAR_M + MARGIN_M) / radius + chunk_step;
        let mut city = world.remove_resource::<City>().expect("city");
        let cells = city
            .lattice
            .get_or_insert_with(Lattice::default)
            .cells_in_band(level, up, 0.0, reach);
        let mut wanted: Vec<(f32, bool, Key, Vec3, Vec<Vec3>)> = Vec::new();
        let (mut near_keys, mut far_keys) = (
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        );
        for c in &cells {
            let key = key_of(canonical(c.point));
            let distance = (c.cell.direction * radius).distance(eye);
            let near = distance <= SHOWN_M
                || (distance <= SHOWN_M + MARGIN_M && city.shown.contains_key(&key));
            if near {
                city.out.remove(&key);
                near_keys.insert(key);
                if distance <= SHOWN_M {
                    wanted.push((
                        distance,
                        false,
                        key,
                        c.cell.direction,
                        c.neighbor_directions.clone(),
                    ));
                }
            }
            // the far silhouettes where no near chunk stands to stay, laid
            // from just inside the near reach so they are there as it goes,
            // and kept until a near chunk takes over from them
            let far_shown = city.far_shown.contains_key(&key);
            let far = distance <= FAR_M + if far_shown { MARGIN_M } else { 0.0 }
                && (distance > SHOWN_M - MARGIN_M || far_shown)
                && !(near && city.shown.contains_key(&key));
            if far {
                far_keys.insert(key);
                wanted.push((
                    distance,
                    true,
                    key,
                    c.cell.direction,
                    c.neighbor_directions.clone(),
                ));
            }
        }
        // MEASUREMENT (design 51): `PBD_CITY_HOLES=1` logs the chunks in the
        // near reach that neither tier draws, and the near ones still fading
        // in from nothing (no far silhouettes under them)
        if std::env::var_os("PBD_CITY_HOLES").is_some() {
            let in_reach: Vec<Key> = cells
                .iter()
                .filter(|c| (c.cell.direction * radius).distance(eye) <= SHOWN_M)
                .map(|c| key_of(canonical(c.point)))
                .collect();
            let holes = in_reach
                .iter()
                .filter(|k| !city.shown.contains_key(k) && !city.far_shown.contains_key(k))
                .count();
            let mut fading = 0;
            let mut roots = world.query::<(&ChunkRoot, &Faded)>();
            for k in &in_reach {
                if let Some(&e) = city.shown.get(k)
                    && let Ok((root, faded)) = roots.get(world, e)
                    && !root.swapping
                    && faded.0 > 0.01
                {
                    fading += 1;
                }
            }
            info!(
                "CITY_HOLES {holes} bare, {fading} fading in from nothing, of {} in the near reach",
                in_reach.len()
            );
        }
        // Leaving: a near chunk out of reach (kept while its far silhouettes
        // are laid to take over from it, if it is still in the far reach), a
        // far one out of reach.
        let leaving: Vec<Key> = city
            .shown
            .keys()
            .copied()
            .filter(|k| !near_keys.contains(k))
            .collect();
        for k in leaving {
            if far_keys.contains(&k) {
                city.out.insert(k);
                continue;
            }
            city.out.remove(&k);
            if let Some(e) = city.shown.remove(&k)
                && let Some(mut root) = world.get_mut::<ChunkRoot>(e)
            {
                root.leaving = true;
            }
        }
        let far_leaving: Vec<Key> = city
            .far_shown
            .keys()
            .copied()
            .filter(|k| !far_keys.contains(k))
            .collect();
        for k in far_leaving {
            if let Some(e) = city.far_shown.remove(&k)
                && let Some(mut root) = world.get_mut::<ChunkRoot>(e)
            {
                root.leaving = true;
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        city.queue = wanted
            .into_iter()
            .filter(|(_, far, key, _, _)| {
                if *far {
                    !city.far_shown.contains_key(key)
                } else {
                    !city.shown.contains_key(key)
                }
            })
            .map(|(_, far, key, c, o)| (far, key, c, o))
            .collect();
        world.insert_resource(city);
    }
    // Lay what is wanted as threads come free, every frame.
    if viewer(world).is_none() {
        return;
    }
    let mut city = world.remove_resource::<City>().expect("city");
    let parts = city
        .parts
        .get_or_insert_with(|| {
            Arc::new(read_parts().unwrap_or_else(|e| panic!("metropoline_props: {e}")))
        })
        .clone();
    let mut queue = std::mem::take(&mut city.queue);
    queue.retain(|(far, key, centre, others)| {
        let (cutting, cap) = if *far {
            (&city.far_cutting, FAR_IN_FLIGHT)
        } else {
            (&city.cutting, IN_FLIGHT)
        };
        if cutting.len() >= cap {
            return true;
        }
        if cutting.iter().any(|(k, _)| k == key) {
            return false;
        }
        let parts = parts.clone();
        let half = chunk_step * 0.75;
        let (centre, others) = (*centre, others.clone());
        let far_tier = *far;
        let task = AsyncComputeTaskPool::get()
            .spawn(async move { cut_chunk(centre, others, half, &parts, avenue, far_tier) });
        if *far {
            city.far_cutting.push((*key, task));
        } else {
            city.cutting.push((*key, task));
        }
        false
    });
    city.queue = queue;
    world.insert_resource(city);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MEASUREMENT: how many of a chunk's lots are kept and built.
    #[test]
    #[ignore]
    fn a_chunk_s_lots() {
        crate::planet::switch_generator(4004).unwrap();
        let cfg = terrain_config();
        let eco = cfg.ecumenopolis.unwrap();
        let level = cfg.finest_level - eco.lot_levels - CHUNK_LEVELS;
        let step = 1.2087 / (1u32 << level) as f32;
        let lat = (-28.6f32).to_radians();
        let up = Vec3::new(lat.cos(), lat.sin(), 0.0);
        let mut lattice = Lattice::default();
        let chunks = lattice.cells_in_band(level, up, 0.0, step * 2.0);
        let parts = read_parts().unwrap();
        for c in chunks.iter().take(4) {
            let cut = cut_chunk(
                c.cell.direction,
                c.neighbor_directions.clone(),
                step * 0.75,
                &parts,
                Avenue(None),
                false,
            )
            .unwrap();
            let dry = (0..200)
                .filter(|i| {
                    let a = *i as f32 * 0.7;
                    let d = (c.cell.direction
                        + Vec3::new(a.cos(), (a * 1.3).sin(), a.sin()) * step * 0.4)
                        .normalize();
                    ecumenopolis::dry(cfg, d)
                })
                .count();
            let (mut sea, mut river) = (0, 0);
            for i in 0..200 {
                let a = i as f32 * 0.7;
                let d = (c.cell.direction
                    + Vec3::new(a.cos(), (a * 1.3).sin(), a.sin()) * step * 0.4)
                    .normalize();
                sea += (pbd_core::planet_gen::surface_altitude(cfg, d) < cfg.sea_level_m) as u32;
                river += pbd_core::planet_gen::in_river(cfg, d) as u32;
            }
            eprintln!(
                "chunk {:?}: {} buildings, {dry}/200 dry, {sea} sea, {river} river",
                c.point, cut.buildings
            );
        }
    }

    /// Every building, the lamp and the skyway are in the baked file, each
    /// part in a settlement texture with its manifest row (and its glow
    /// twin where it burns at night).
    #[test]
    fn the_baked_city_is_there() {
        let parts = read_parts().expect("metropoline_props");
        let manifest = include_str!("../../../assets/textures/settlement/manifest.ron");
        let row = |t: &str| manifest.contains(&format!("name: \"{t}\""));
        for name in PROTOTYPES.iter().map(|p| p.name).chain(["lamp", "skyway"]) {
            let meshes = parts.get(name).unwrap_or_else(|| panic!("no {name}"));
            for (mesh, texture) in meshes {
                assert!(
                    row(texture),
                    "{}'s {texture} has no manifest row",
                    mesh.name
                );
                if !matches!(texture.as_str(), "metro_roof" | "metro_deck") {
                    assert!(row(&format!("{texture}_glow")), "{texture} has no glow");
                }
                assert!(!mesh.normals.is_empty() && !mesh.uvs.is_empty());
            }
        }
        // A building's roof is its prototype's height (a spire's top is
        // its needle's foot).
        for p in PROTOTYPES {
            let top = parts[p.name]
                .iter()
                .flat_map(|(m, _)| m.positions.iter().map(|q| q[1]))
                .fold(f32::MIN, f32::max);
            let needle = if p.kind == ecumenopolis::Kind::Spire {
                36.0
            } else {
                0.0
            };
            assert!((top - p.height_m - needle).abs() < 0.01, "{} {top}", p.name);
        }
    }

    /// Design 28: a far silhouette is a closed loft of its footprint to its
    /// roof, its walls facing out and its roof up, a few dozen vertices
    /// against the baked building's hundreds.
    #[test]
    fn a_far_silhouette_stands_to_its_roof() {
        for (i, proto) in PROTOTYPES.iter().enumerate() {
            let b = Building {
                lot: 0,
                direction: Vec3::Y,
                proto: i,
                base_m: 0.0,
                drop_m: 2.0,
                axis: Vec3::X,
                cell_m: 2.833,
            };
            let (mut bufs, mut roofs) = (BTreeMap::new(), Buf::default());
            far_silhouette(
                &mut bufs,
                &mut roofs,
                *proto,
                &b,
                Quat::IDENTITY,
                Vec3::ZERO,
            );
            let mut walls = Buf::default();
            for (texture, buf) in &bufs {
                if texture == "metro_deck" {
                    // the ledges face up, as a roof does
                    assert!(buf.normals.iter().all(|n| n[1] > 0.99), "{}", proto.name);
                    continue;
                }
                let first = walls.positions.len() as u32;
                walls.positions.extend_from_slice(&buf.positions);
                walls.normals.extend_from_slice(&buf.normals);
                walls.indices.extend(buf.indices.iter().map(|i| i + first));
            }
            let top = walls
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::MIN, f32::max);
            let foot = walls
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::MAX, f32::min);
            // the bake's top: its roof, and a spire's needle over it
            let needle = if proto.kind == ecumenopolis::Kind::Spire {
                NEEDLE_M
            } else {
                0.0
            };
            assert!(
                (top - proto.height_m - needle).abs() < 1e-3,
                "{} top {top}",
                proto.name
            );
            assert!((foot + 2.0).abs() < 1e-3);
            assert!(walls.positions.len() <= 7 * 6 * 4, "{}", proto.name);
            for (p, n) in walls.positions.iter().zip(&walls.normals) {
                let out = Vec3::new(p[0], 0.0, p[2]);
                if out.length() < 1e-3 {
                    continue; // the needle's tip
                }
                assert!(
                    Vec3::from(*n).dot(out.normalize()) > 0.3,
                    "{} wall faces in",
                    proto.name
                );
            }
            assert!(roofs.normals.iter().all(|n| n[1] > 0.99));
            // its triangles wind to face their normals
            for (texture, buf) in bufs.iter().chain([(&"metro_roof".to_string(), &roofs)]) {
                for t in buf.indices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(buf.positions[t[k] as usize]));
                    let face = (b - a).cross(c - a);
                    if face.length() < 1e-6 {
                        continue; // a cap's degenerate inner ring
                    }
                    assert!(
                        face.dot(Vec3::from(buf.normals[t[0] as usize])) > 0.0,
                        "{} {texture} winds away",
                        proto.name
                    );
                }
            }
        }
    }

    /// Design 50, the owner: "need to use the same textures". A far
    /// silhouette is its bake's sections: each wall texture the baked
    /// building wears above its foot, the far one wears, over the same
    /// heights, at the same v (`-y / 24`, storeys and lit bays at the same
    /// heights), and at the same scale at its top.
    #[test]
    fn a_far_silhouette_is_its_bake() {
        let parts = read_parts().expect("metropoline_props");
        for (i, proto) in PROTOTYPES.iter().enumerate() {
            // each wall texture's heights and v over the ground, by tier
            let mut near: BTreeMap<String, (f32, f32, f32, f32)> = BTreeMap::new();
            let span = |m: &mut BTreeMap<String, (f32, f32, f32, f32)>, t: &str, y: f32, v: f32| {
                let e = m
                    .entry(t.to_string())
                    .or_insert((f32::MAX, f32::MIN, f32::MAX, f32::MIN));
                *e = (e.0.min(y), e.1.max(y), e.2.min(v), e.3.max(v));
            };
            let wall = |t: &str| !matches!(t, "metro_roof" | "metro_deck" | "metro_podium");
            for (m, texture) in &parts[proto.name] {
                if !wall(texture) {
                    continue;
                }
                for (p, uv) in m.positions.iter().zip(&m.uvs) {
                    if p[1] >= 3.0 {
                        span(&mut near, texture, p[1], uv[1]);
                    }
                }
            }
            let b = Building {
                lot: 0,
                direction: Vec3::Y,
                proto: i,
                base_m: 0.0,
                drop_m: 2.0,
                axis: Vec3::X,
                cell_m: BAKED_CELL_M,
            };
            let (mut bufs, mut roofs) = (BTreeMap::new(), Buf::default());
            far_silhouette(
                &mut bufs,
                &mut roofs,
                *proto,
                &b,
                Quat::IDENTITY,
                Vec3::ZERO,
            );
            let mut far = BTreeMap::new();
            for (texture, buf) in &bufs {
                if !wall(texture) {
                    continue;
                }
                for (p, uv) in buf.positions.iter().zip(&buf.uvs) {
                    if p[1] >= 3.0 {
                        span(&mut far, texture, p[1], uv[1]);
                    }
                }
            }
            assert_eq!(
                near.keys().collect::<Vec<_>>(),
                far.keys().collect::<Vec<_>>(),
                "{}: the same wall textures",
                proto.name
            );
            for (texture, n) in &near {
                let f = far[texture];
                for (a, b, what) in [(n.0, f.0, "foot"), (n.1, f.1, "top")] {
                    assert!(
                        (a - b).abs() < 0.5,
                        "{} {texture} {what}: near {a} far {b}",
                        proto.name
                    );
                }
                for (a, b) in [(n.2, f.2), (n.3, f.3)] {
                    assert!(
                        (a - b).abs() < 0.05,
                        "{} {texture} v: near {a} far {b}",
                        proto.name
                    );
                }
            }
            // its roof (a spire's needle's foot) at the bake's top scale
            let top = sections(*proto, 2.0).last().copied().expect("a band");
            let far_top = roofs
                .positions
                .iter()
                .map(|p| Vec3::new(p[0], 0.0, p[2]).length())
                .fold(0.0_f32, f32::max);
            let r = (proto.k as f32 + 0.5) * BAKED_CELL_M * 0.86;
            assert!((far_top - r * top.s1).abs() < 1e-2, "{}", proto.name);
        }
    }

    /// Every tier wears a texture's one look (design 39): white albedo and
    /// the windows at `GLOW` for every wall texture the near buildings or
    /// the far silhouettes draw with, none on roofs and decks. A tower is
    /// the same brightness whichever tier draws it; nothing dims it by its
    /// distance (no `DimsWithDistance` row, no far shade).
    #[test]
    fn every_tier_wears_the_same_material() {
        let rows: Vec<PropRow> = ron::from_str(PROPS_RON).expect("the props table");
        let mut textures: Vec<&str> = rows.iter().map(|r| r.texture.as_str()).collect();
        // the far silhouettes' own (`cut_chunk`)
        textures.extend([
            "metro_hab",
            "metro_glass",
            "metro_fin",
            "metro_podium",
            "metro_crown",
            "metro_roof",
        ]);
        for texture in textures {
            let (albedo, glow) = look_of(texture);
            assert_eq!(albedo, Color::WHITE, "{texture}");
            match texture {
                "metro_roof" | "metro_deck" => assert!(glow.is_none(), "{texture}"),
                _ => assert_eq!(glow, Some(LinearRgba::rgb(GLOW, GLOW, GLOW)), "{texture}"),
            }
        }
        let shader = include_str!("../../../assets/shaders/field_lit.wgsl");
        assert!(!shader.contains("CITY_DIM"), "no city dimming by distance");
        assert!(!shader.contains("CITY_FAR_SHADE"), "no far shade");
    }

    /// The share of a wall texture's face whose window burns at night (its
    /// `_glow` map lit), read off the committed art.
    fn lit_share(texture: &str) -> f32 {
        let path = format!(
            "{}/../../assets/textures/settlement/{texture}_glow.png",
            env!("CARGO_MANIFEST_DIR")
        );
        let img = image::open(&path).expect("a glow map").to_rgb8();
        let lit = img
            .pixels()
            .filter(|p| p.0.iter().copied().max().unwrap_or(0) > 40)
            .count();
        lit as f32 / (img.width() * img.height()) as f32
    }

    /// The lit share of the walls (faces across, over the ground), by area:
    /// the podium left out, a band at the foot both tiers lay alike whose
    /// baked plinth reaches below the ground.
    fn walls_lit<'a>(walls: impl Iterator<Item = ([Vec3; 3], &'a str)>) -> f32 {
        let (mut area, mut lit) = (0.0, 0.0);
        let mut shares = BTreeMap::new();
        for (t, texture) in walls {
            if matches!(texture, "metro_roof" | "metro_deck" | "metro_podium") {
                continue;
            }
            let n = (t[1] - t[0]).cross(t[2] - t[0]);
            let centre = (t[0] + t[1] + t[2]) / 3.0;
            if n.length() < 1e-9 || n.normalize().y.abs() > 0.5 || centre.y < 0.0 {
                continue;
            }
            let share = *shares
                .entry(texture.to_string())
                .or_insert_with(|| lit_share(texture));
            area += n.length() * 0.5;
            lit += n.length() * 0.5 * share;
        }
        lit / area.max(1e-6)
    }

    /// The far tier wears the near buildings' textures as they lay them
    /// (design 46, the owner: "these really bright buildings are actually
    /// missing textures and you are just shading them as solid gold?"): a
    /// far tower's walls burn as much of their face at night as the baked
    /// tower's do, not all of it in the glass texture.
    #[test]
    fn a_far_silhouette_burns_as_its_building_does() {
        let parts = read_parts().expect("metropoline_props");
        let mut off = Vec::new();
        for (i, proto) in PROTOTYPES.iter().enumerate() {
            let near = walls_lit(parts[proto.name].iter().flat_map(|(m, texture)| {
                m.indices.chunks(3).map(move |t| {
                    (
                        [0, 1, 2].map(|k| Vec3::from(m.positions[t[k] as usize])),
                        texture.as_str(),
                    )
                })
            }));
            let b = Building {
                lot: 0,
                direction: Vec3::Y,
                proto: i,
                base_m: 0.0,
                drop_m: 0.0,
                axis: Vec3::X,
                cell_m: BAKED_CELL_M,
            };
            let mut bufs: BTreeMap<String, Buf> = BTreeMap::new();
            let mut roofs = Buf::default();
            far_silhouette(
                &mut bufs,
                &mut roofs,
                *proto,
                &b,
                Quat::IDENTITY,
                Vec3::ZERO,
            );
            let far = walls_lit(bufs.iter().flat_map(|(texture, buf)| {
                buf.indices.chunks(3).map(move |t| {
                    (
                        [0, 1, 2].map(|k| Vec3::from(buf.positions[t[k] as usize])),
                        texture.as_str(),
                    )
                })
            }));
            eprintln!("{}: near {near:.3} far {far:.3}", proto.name);
            if (far / near - 1.0).abs() >= 0.15 {
                off.push(format!("{} far {far:.3} near {near:.3}", proto.name));
            }
        }
        assert!(off.is_empty(), "far walls burn unlike near: {off:?}");
    }
}
