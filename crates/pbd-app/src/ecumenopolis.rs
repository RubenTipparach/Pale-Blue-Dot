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

use crate::field_light::{Faded, GlowsAtNight, LitByField, LitLikeTerrain};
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
/// How brightly the lit windows burn at night (the `_glow` maps' gain).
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
    materials: BTreeMap<String, Handle<StandardMaterial>>,
    shown: BTreeMap<Key, Entity>,
    cutting: Vec<(Key, Task<Option<Cut>>)>,
    since: f32,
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

fn viewer(world: &mut World) -> Option<Vec3> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>();
    cameras
        .iter(world)
        .find(|(c, _)| c.is_active)
        .map(|(_, at)| (at.translation().as_dvec3() - centre).as_vec3())
}

/// A texture's shared material: its albedo, and its `_glow` twin as the
/// emissive the field-lit pass burns at night.
fn material(world: &mut World, texture: &str) -> Handle<StandardMaterial> {
    if let Some(h) = world.resource::<City>().materials.get(texture) {
        return h.clone();
    }
    let assets = world.resource::<AssetServer>();
    let base = crate::towns::texture(assets, texture);
    let glows = !matches!(texture, "metro_roof" | "metro_deck");
    let glow = glows.then(|| crate::towns::texture(assets, &format!("{texture}_glow")));
    let handle = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(base),
            emissive: if glows {
                LinearRgba::rgb(GLOW, GLOW, GLOW)
            } else {
                LinearRgba::BLACK
            },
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

fn spawn_chunk(world: &mut World, cut: Cut) -> Entity {
    let frame = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let root = world
        .spawn((
            Name::new("City chunk"),
            ChunkRoot { leaving: false },
            TownRoot,
            LitByField,
            LitLikeTerrain,
            GlowsAtNight,
            Faded(1.0),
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
        let goal = if root.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if root.leaving && faded.0 >= 1.0 {
            gone.push(entity);
        }
    }
    for e in gone {
        world.entity_mut(e).despawn();
    }
    // Chunks laid.
    let mut done = Vec::new();
    {
        let mut city = world.resource_mut::<City>();
        let mut i = 0;
        while i < city.cutting.len() {
            if let Some(cut) = block_on(future::poll_once(&mut city.cutting[i].1)) {
                let (key, _) = city.cutting.swap_remove(i);
                done.push((key, cut));
            } else {
                i += 1;
            }
        }
    }
    for (key, cut) in done {
        let Some(cut) = cut else {
            continue;
        };
        let meshes = cut.bufs.values().filter(|b| !b.indices.is_empty()).count();
        let spire = cut.spire.map(pbd_core::farms::degrees);
        info!(
            "CITY chunk {key:?}: {} buildings in {meshes} meshes, {} ms laying, {} standing; spire {spire:?}",
            cut.buildings,
            cut.took_ms,
            world.resource::<City>().shown.len() + 1
        );
        let root = spawn_chunk(world, cut);
        world.resource_mut::<City>().shown.insert(key, root);
    }
    {
        let mut city = world.resource_mut::<City>();
        city.since += dt;
        if city.since < LOOK_S {
            return;
        }
        city.since = 0.0;
    }
    let Some(eye) = viewer(world) else {
        return;
    };
    let radius = planet_radius();
    let level = cfg.finest_level - eco.lot_levels - CHUNK_LEVELS;
    let chunk_step = 1.2087 / (1u32 << level) as f32;
    let up = eye.normalize_or(Vec3::Y);
    // The chunks in reach, nearest first: their centres and neighbours.
    let reach = (SHOWN_M + MARGIN_M) / radius + chunk_step;
    let mut city = world.remove_resource::<City>().expect("city");
    let cells = city
        .lattice
        .get_or_insert_with(Lattice::default)
        .cells_in_band(level, up, 0.0, reach);
    let parts = city
        .parts
        .get_or_insert_with(|| {
            Arc::new(read_parts().unwrap_or_else(|e| panic!("metropoline_props: {e}")))
        })
        .clone();
    let mut wanted: Vec<(f32, Key, Vec3, Vec<Vec3>)> = Vec::new();
    let mut keys = std::collections::BTreeSet::new();
    for c in &cells {
        let key = key_of(canonical(c.point));
        let distance = (c.cell.direction * radius).distance(eye);
        if distance <= SHOWN_M {
            keys.insert(key);
            wanted.push((
                distance,
                key,
                c.cell.direction,
                c.neighbor_directions.clone(),
            ));
        } else if distance <= SHOWN_M + MARGIN_M && city.shown.contains_key(&key) {
            keys.insert(key);
        }
    }
    // Leaving.
    let leaving: Vec<Key> = city
        .shown
        .keys()
        .copied()
        .filter(|k| !keys.contains(k))
        .collect();
    for k in leaving {
        if let Some(e) = city.shown.remove(&k)
            && let Some(mut root) = world.get_mut::<ChunkRoot>(e)
        {
            root.leaving = true;
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, key, centre, others) in wanted {
        if city.cutting.len() >= IN_FLIGHT {
            break;
        }
        if city.shown.contains_key(&key) || city.cutting.iter().any(|(k, _)| *k == key) {
            continue;
        }
        let parts = parts.clone();
        let half = chunk_step * 0.75;
        let task = AsyncComputeTaskPool::get()
            .spawn(async move { cut_chunk(centre, others, half, &parts, avenue) });
        city.cutting.push((key, task));
    }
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
}
