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
/// The boats and buoys on its seas (design 52, `tools/art/metropoline_boats.py`).
const BOATS: &[u8] = include_bytes!("../../../assets/models/props/metropoline_boats.glb");
const BOATS_RON: &str = include_str!("../../../assets/models/props/metropoline_boats.ron");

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
/// Laid chunks spawned hidden a frame, at most (design 51: their meshes'
/// upload spread over frames, never a thousand in the landing's).
const STAGE_PER_FRAME: usize = 8;
/// The cell the buildings are baked on, m.
const BAKED_CELL_M: f32 = 2.833;
/// The far city at night, drawn by the terrain pass past the chunks
/// (`city_night_field`): its brightness, its points' spacing, m, and the
/// distance from the eye it is gone within, m.
pub const FAR_FIELD: [f32; 3] = [0.035, 6.0, SHOWN_M * 0.75];
/// The painted field's own numbers (`planet_surface.wgsl`): its tint, its
/// gain and its mean where a pixel holds many points, at a district level
/// of one (design 52; a test holds them to the shader's).
pub const FAR_LIGHT_TINT: [f32; 3] = [1.0, 0.70, 0.36];
pub const FAR_LIGHT_GAIN: f32 = 3.0;
pub const CITY_FAR_MEAN: f32 = 0.3;
/// The sea's lights from afar (design 52, `water.wgsl`'s
/// `sea_night_lights`): their brightness, their points' spacing, m, and the
/// distance from the eye they are gone within, m (the boats' own lights are
/// drawn there).
pub const SEA_FIELD: [f32; 3] = [0.3, 120.0, SHOWN_M * 0.75];
/// The sea's lights' share of points lit, their mean where a pixel holds
/// many, and their colours (`water.wgsl`'s, a test holds them).
pub const SEA_LIGHT_SHARE: f32 = 0.35;
pub const SEA_LIGHT_FAR_MEAN: f32 = 0.07;
pub const SEA_LIGHT_COLOURS: [[f32; 3]; 4] = [
    [1.00, 0.95, 0.85],
    [1.00, 0.25, 0.20],
    [0.25, 1.00, 0.45],
    [1.00, 0.85, 0.35],
];

/// The water's lane for the sea's lights from afar (design 52): zeros on a
/// world that is not an ecumenopolis.
pub fn sea_lights_lane() -> Vec4 {
    let cfg = terrain_config();
    if cfg.ecumenopolis.is_none() {
        return Vec4::ZERO;
    }
    let [gain, spacing, near] = SEA_FIELD;
    Vec4::new(gain, spacing, near, cfg.radius_m)
}

/// What an ecumenopolis's night side burns seen from afar at a direction,
/// linear RGB (design 52): the painted field's mean over the city (its
/// district's palette and level) and over the sea the mean of its boats'
/// lights; what the far sphere's night map holds, so the far sphere and the
/// live planet's painted field agree at the hand-over. Rivers and canals are
/// dark (their water stands over the paving).
pub fn far_night(cfg: &pbd_core::planet_gen::TerrainConfig, direction: Vec3) -> [f32; 3] {
    let d = direction.normalize_or(Vec3::Y);
    if pbd_core::planet_gen::surface_altitude(cfg, d) < cfg.sea_level_m {
        let k = SEA_FIELD[0] * SEA_LIGHT_SHARE * SEA_LIGHT_FAR_MEAN * 0.25;
        return std::array::from_fn(|c| k * SEA_LIGHT_COLOURS.iter().map(|l| l[c]).sum::<f32>());
    }
    if pbd_core::rivers::floods(cfg, d) {
        return [0.0; 3];
    }
    let tint = ecumenopolis::district_light(d * cfg.radius_m);
    let k = FAR_LIGHT_GAIN * FAR_FIELD[0] * CITY_FAR_MEAN;
    std::array::from_fn(|c| FAR_LIGHT_TINT[c] * tint[c] * k)
}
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

#[derive(serde::Deserialize)]
struct BoatRow {
    model: String,
    part: String,
    texture: String,
    #[allow(dead_code)]
    glow: Option<String>,
    #[allow(dead_code)]
    length_m: f32,
}

/// The baked parts of each building, lamp, skyway, boat and buoy: (mesh,
/// texture).
type Parts = BTreeMap<String, Vec<(BakeMesh, String)>>;

fn read_parts() -> Result<Parts, String> {
    let rows: Vec<PropRow> = ron::from_str(PROPS_RON).map_err(|e| e.to_string())?;
    let boats: Vec<BoatRow> = ron::from_str(BOATS_RON).map_err(|e| e.to_string())?;
    let meshes = crate::models::read_glb(PROPS)?;
    let boat_meshes = crate::models::read_glb(BOATS)?;
    let mut parts = Parts::new();
    let rows = rows
        .into_iter()
        .map(|r| (r.model, r.part, r.texture, &meshes))
        .chain(
            boats
                .into_iter()
                .map(|r| (r.model, r.part, r.texture, &boat_meshes)),
        );
    for (model, part, texture, from) in rows {
        let mesh = from
            .iter()
            .find(|m| m.name == model)
            .cloned()
            .ok_or_else(|| format!("no mesh {model}"))?;
        parts.entry(part).or_default().push((mesh, texture));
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

/// No district: a boat, a buoy (their u as baked).
const NO_TINT: f32 = 0.0;

/// The u a district's code is carried in, a whole number of these (design
/// 52): every wall, roof and deck's own u lies well within half of it, the
/// textures repeat, so the offset changes no texel, and `field_lit.wgsl`
/// reads the code back as `round(u / DISTRICT_U)`. A vertex colour carried
/// the same light first, and cost 0.6 ms at the 95th percentile on the
/// descent (the Mac, measured): 16 bytes more a vertex over the whole city.
pub const DISTRICT_U: f32 = 64.0;
/// The district levels the code carries (0.6 to 1.4 in these steps).
const DISTRICT_LEVELS: u32 = 16;

/// The district code a building's u carries (design 52), on every tier
/// alike: one plus its palette (`pbd_core::ecumenopolis::district_palette`)
/// times [`DISTRICT_LEVELS`] plus its level's step, times [`DISTRICT_U`];
/// zero is no district.
fn district_code(direction: Vec3, radius: f32) -> f32 {
    let p = direction * radius;
    let palette = ecumenopolis::district_palette(p) as u32;
    let level = ((ecumenopolis::district_level(p) - 0.6) / 0.8 * (DISTRICT_LEVELS - 1) as f32)
        .round()
        .clamp(0.0, (DISTRICT_LEVELS - 1) as f32) as u32;
    (1 + palette * DISTRICT_LEVELS + level) as f32 * DISTRICT_U
}

/// The light a district code stands for: its palette times its level;
/// white for none. `field_lit.wgsl`'s `district_glow`, a test holds them.
pub fn district_glow(u: f32) -> [f32; 3] {
    let code = (u / DISTRICT_U).round() as i32;
    if code <= 0 {
        return [1.0; 3];
    }
    let c = (code - 1) as u32;
    let palette = ecumenopolis::DISTRICT_PALETTE[(c / DISTRICT_LEVELS).min(4) as usize];
    let level = 0.6 + 0.8 * (c % DISTRICT_LEVELS) as f32 / (DISTRICT_LEVELS - 1) as f32;
    palette.map(|v| v * level)
}

/// One baked part into the chunk's buffers, turned, scaled and placed, its
/// u carrying `code` (its district's, [`district_code`]).
fn put_part(
    bufs: &mut BTreeMap<String, Buf>,
    parts: &Parts,
    part: &str,
    (rot, scale, at): (Quat, Vec3, Vec3),
    code: f32,
) {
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
        buf.uvs.extend(mesh.uvs.iter().map(|[u, v]| [u + code, *v]));
        buf.indices.extend(mesh.indices.iter().map(|i| i + first));
    }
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
    /// Laid and spawned hidden, waiting for its set to land (design 51):
    /// its meshes go up to the GPU as it is laid, not all in the landing's
    /// frame, and its fade waits.
    staged: bool,
}

/// A chunk's near and far meshes handing over in one place (design 29: the
/// owner's "buildings popping in and out"): the coming one fades in while
/// the leaving one stands whole, then the leaving one fades out behind it
/// ([`hand_over`], design 51), so one of them is always drawn whole. It
/// starts when its set lands and runs over [`FADE_S`]; then the leaving one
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
    /// The set being laid (design 51): planned for the eye, held until all
    /// of it is laid, then landed in one frame.
    plan: Option<Plan>,
    /// Chunks laid and spawned hidden, not yet shown, by tier (true far)
    /// and key: the set's, and those laid ahead round the point under the
    /// eye so a set coming down on the city finds them laid (design 51).
    cache: BTreeMap<(bool, Key), Entity>,
    /// Cuts laid on threads, waiting their turn to be spawned hidden, a few
    /// a frame ([`STAGE_PER_FRAME`]).
    laid: Vec<(bool, Key, Cut)>,
}

/// A set of the city, as the terrain's sets carry Sequoia's trees (design
/// 51, the owner: "why aren't buildings on this planet working the same way
/// TREES worked on Sequoia"): each chunk in reach and the tier that draws
/// it, and the cuts it needs, laid and held, not shown. While it is laid
/// the set before stands untouched; it lands whole ([`land`]).
#[derive(Default)]
struct Plan {
    near: std::collections::BTreeSet<Key>,
    far: std::collections::BTreeSet<Key>,
    /// The cuts it needs (true far): the chunks no tier stands with yet.
    need: Vec<(bool, Key)>,
}

impl City {
    /// Every cut of the set laid: it may land.
    fn ready(&self) -> bool {
        self.plan
            .as_ref()
            .is_some_and(|p| p.need.iter().all(|n| self.cache.contains_key(n)))
    }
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
    // A point over the radius, about the chunk's centre (f64 before the
    // cast: the chunk is small, the planet is not).
    let local = |d: Vec3, height_m: f32| -> Vec3 {
        (d.as_dvec3() * (radius + height_m) as f64 - origin).as_vec3()
    };
    let stand = |up: Vec3, x: Vec3| {
        let z = x.cross(up).normalize();
        Quat::from_mat3(&Mat3::from_cols(x, up, z))
    };
    // The boats and buoys on its sea lots (design 52), the same baked
    // meshes in both tiers, so a hand-over carries them unchanged. They
    // float at the sea's level, bow along their heading.
    for c in &laid.craft {
        let part = match c.kind {
            ecumenopolis::CraftKind::Boat(i) => ecumenopolis::BOATS[i],
            ecumenopolis::CraftKind::Buoy(i) => ecumenopolis::BUOYS[i],
        };
        put_part(
            &mut bufs,
            parts,
            part,
            (
                stand(c.direction, c.heading),
                Vec3::ONE,
                local(c.direction, cfg.sea_level_m),
            ),
            NO_TINT,
        );
    }
    if far {
        // The far city: every building's silhouette, no lamps, no skyways
        // (design 50: the same buildings the near tier lays, flats too).
        let mut roofs = Buf::default();
        for b in &laid.buildings {
            let proto = PROTOTYPES[b.proto];
            let rot = stand(b.direction, b.axis);
            let at = local(b.direction, b.base_m);
            let code = district_code(b.direction, radius);
            far_silhouette(&mut bufs, &mut roofs, proto, b, (rot, at), code);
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
        put_part(
            &mut bufs,
            parts,
            PROTOTYPES[b.proto].name,
            (
                stand(b.direction, b.axis),
                Vec3::new(s, 1.0, s),
                local(b.direction, b.base_m),
            ),
            district_code(b.direction, radius),
        );
    }
    for lamp in &laid.lamps {
        let x = (Vec3::X - lamp.direction * lamp.direction.x).normalize_or(Vec3::Z);
        put_part(
            &mut bufs,
            parts,
            "lamp",
            (
                stand(lamp.direction, x),
                Vec3::ONE,
                local(lamp.direction, lamp.base_m),
            ),
            district_code(lamp.direction, radius),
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
        put_part(
            &mut bufs,
            parts,
            "skyway",
            (
                Quat::from_mat3(&Mat3::from_cols(x, up, along)),
                Vec3::new(1.0, 1.0, length),
                start,
            ),
            district_code(way.from.direction, radius),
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
    (rot, at): (Quat, Vec3),
    code: f32,
) {
    // the hexagon of the bake's outline's area: the cluster's own reach
    // (design 51: at 0.86 of it the far roofs were a quarter smaller and
    // the far city lighter from above than the near one)
    let r = (proto.k as f32 + 0.5) * b.cell_m;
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
                buf.uvs.push([q.x / 3.0 + code, q.z / 3.0]);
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
                walls.uvs.push([uv[0] + code, uv[1]]);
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
                fin.uvs.push([uv[0] + code, uv[1]]);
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
                staged: false,
            },
            TownRoot,
            LitByField,
            LitLikeTerrain,
            GlowsAtNight,
            // it fades in, by itself or as a hand-over's first half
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

/// Spawn a laid chunk hidden, waiting for its set (design 51).
fn stage(world: &mut World, cut: Cut) -> Entity {
    let root = spawn_chunk(world, cut, false);
    if let Some(mut r) = world.get_mut::<ChunkRoot>(root) {
        r.staged = true;
    }
    world.entity_mut(root).insert(Visibility::Hidden);
    root
}

/// A hand-over's two fades at `share` of its time (design 51): the coming
/// chunk fades in over the first half while the one it replaces stands
/// whole, and that one fades out over the second half behind it, whole. One
/// of the two is always drawn whole, so the ground never shows through
/// where their shapes differ, as it did when the two dissolved through
/// complementary halves of one mask. `Faded` shares, 0 whole and 1 gone.
fn hand_over(share: f32) -> (f32, f32) {
    let share = share.clamp(0.0, 1.0);
    ((1.0 - 2.0 * share).max(0.0), (2.0 * share - 1.0).max(0.0))
}

/// Land a set (design 51): every cut of it spawned in this one frame, each
/// over what it replaces by the timed cross-fade (a near chunk over its far
/// silhouettes, or those over a near chunk leaving), a chunk with nothing
/// under it fading in, and every chunk the set no longer holds fading out,
/// all over the same [`FADE_S`]. The set before stood untouched until now.
fn land(world: &mut World, plan: Plan) {
    // a chunk whose other tier is still fading in waits for the next set:
    // a hand-over starts from a chunk drawn whole, never from one half in
    let mut deferred = std::collections::BTreeSet::new();
    for (far, key) in plan.need {
        let other = {
            let city = world.resource::<City>();
            if far {
                city.shown.get(&key).copied()
            } else {
                city.far_shown.get(&key).copied()
            }
        };
        if let Some(e) = other
            && world
                .get::<ChunkRoot>(e)
                .is_some_and(|r| !r.swapping && !r.leaving)
            && world.get::<Faded>(e).is_some_and(|f| f.0 > 0.0)
        {
            deferred.insert((!far, key));
            continue;
        }
        let Some(root) = world.resource_mut::<City>().cache.remove(&(far, key)) else {
            continue;
        };
        // what it takes over from: the other tier's chunk in its place
        let over = {
            let mut city = world.resource_mut::<City>();
            if far {
                city.shown.remove(&key)
            } else {
                city.far_shown.remove(&key)
            }
        };
        if let Some(mut r) = world.get_mut::<ChunkRoot>(root) {
            r.staged = false;
            r.swapping = over.is_some();
        }
        world.entity_mut(root).insert(Visibility::Inherited);
        // MEASUREMENT (design 50): `PBD_CITY_TIER_ONLY=near|far` hides the
        // other tier, to see which draws what at the seam
        if let Ok(only) = std::env::var("PBD_CITY_TIER_ONLY")
            && (only == "near") == far
        {
            world.entity_mut(root).insert(Visibility::Hidden);
        }
        {
            let mut city = world.resource_mut::<City>();
            if far {
                city.far_shown.insert(key, root);
            } else {
                city.shown.insert(key, root);
            }
        }
        if let Some(leaving) = over {
            world.resource_mut::<City>().swaps.push(Swap {
                coming: root,
                leaving,
                share: 0.0,
            });
            if let Some(mut r) = world.get_mut::<ChunkRoot>(leaving) {
                r.swapping = true;
            }
        }
    }
    // what the set no longer holds fades out with the landing
    let mut city = world.resource_mut::<City>();
    let gone: Vec<Entity> = {
        let near: Vec<Key> = city
            .shown
            .keys()
            .copied()
            .filter(|k| !plan.near.contains(k) && !deferred.contains(&(false, *k)))
            .collect();
        let far: Vec<Key> = city
            .far_shown
            .keys()
            .copied()
            .filter(|k| !plan.far.contains(k) && !deferred.contains(&(true, *k)))
            .collect();
        let mut gone: Vec<Entity> = near.iter().filter_map(|k| city.shown.remove(k)).collect();
        gone.extend(far.iter().filter_map(|k| city.far_shown.remove(k)));
        gone
    };
    for e in gone {
        if let Some(mut root) = world.get_mut::<ChunkRoot>(e) {
            root.leaving = true;
        }
    }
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
        city.plan = None;
        city.cache.clear();
        city.laid.clear();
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
        if root.swapping || root.staged {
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
        let (coming, leaving) = hand_over(swap.share);
        for (root, faded) in [(swap.coming, coming), (swap.leaving, leaving)] {
            if let Some(mut f) = world.get_mut::<Faded>(root) {
                f.0 = faded;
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
    // Chunks laid, near and far: held, not shown, until a set lands them.
    let laid: Vec<(bool, Key, Cut)> = {
        let mut city = world.resource_mut::<City>();
        let mut done = Vec::new();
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
                    if let Some(cut) = cut {
                        done.push((far, key, cut));
                    }
                } else {
                    i += 1;
                }
            }
        }
        city.laid.extend(done);
        let n = city.laid.len().min(STAGE_PER_FRAME);
        city.laid.drain(..n).collect()
    };
    {
        for (far, key, cut) in laid {
            if !far {
                let meshes = cut.bufs.values().filter(|b| !b.indices.is_empty()).count();
                let spire = cut.spire.map(pbd_core::farms::degrees);
                info!(
                    "CITY chunk {key:?}: {} buildings in {meshes} meshes, {} ms laying; spire {spire:?}",
                    cut.buildings, cut.took_ms
                );
            }
            let root = stage(world, cut);
            world.resource_mut::<City>().cache.insert((far, key), root);
        }
    }
    // The set lands whole once all of it is laid.
    if world.resource::<City>().ready() {
        let plan = world.resource_mut::<City>().plan.take().expect("a set");
        land(world, plan);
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
    // MEASUREMENT (design 51): `PBD_CITY_HOLES=1` logs, every look, the
    // chunks in reach (out to `FAR_M`) that no tier draws, and those drawn
    // under half (fading in from nothing past its middle)
    if look
        && std::env::var_os("PBD_CITY_HOLES").is_some()
        && let Some(eye) = viewer(world)
    {
        let up = eye.normalize_or(Vec3::Y);
        let reach = (FAR_M + MARGIN_M) / radius + chunk_step;
        let mut city = world.remove_resource::<City>().expect("city");
        let cells = city
            .lattice
            .get_or_insert_with(Lattice::default)
            .cells_in_band(level, up, 0.0, reach);
        let in_reach: Vec<Key> = cells
            .iter()
            .filter(|c| (c.cell.direction * radius).distance(eye) <= FAR_M)
            .map(|c| key_of(canonical(c.point)))
            .collect();
        let (mut bare, mut thin) = (0, 0);
        let mut roots = world.query::<(&ChunkRoot, &Faded)>();
        for k in &in_reach {
            let drawn: Vec<Entity> = [city.shown.get(k), city.far_shown.get(k)]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            if drawn.is_empty() {
                bare += 1;
            } else if drawn.iter().all(|&e| {
                roots
                    .get(world, e)
                    .is_ok_and(|(r, f)| !r.swapping && f.0 > 0.5)
            }) {
                thin += 1;
            }
        }
        let (cached, queued) = (city.cache.len(), city.queue.len());
        world.insert_resource(city);
        info!(
            "CITY_HOLES {bare} bare, {thin} under half drawn, of {} in reach; {cached} laid ahead, {queued} queued",
            in_reach.len()
        );
    }
    if look
        && world.resource::<City>().plan.is_none()
        && let Some(eye) = viewer(world)
    {
        let up = eye.normalize_or(Vec3::Y);
        // The chunks in reach, nearest first: their centres and neighbours.
        let reach = (FAR_M + MARGIN_M) / radius + chunk_step;
        let mut city = world.remove_resource::<City>().expect("city");
        let cells = city
            .lattice
            .get_or_insert_with(Lattice::default)
            .cells_in_band(level, up, 0.0, reach);
        let (mut near_keys, mut far_keys) = (
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        );
        // what the set needs laid, and what is laid ahead: (order, far, key,
        // centre, neighbours); the set's first, nearest first
        let mut need = Vec::new();
        let mut wanted: Vec<(f32, bool, Key, Vec3, Vec<Vec3>)> = Vec::new();
        let mut ahead: Vec<(f32, bool, Key, Vec3, Vec<Vec3>)> = Vec::new();
        let mut keep = std::collections::BTreeSet::new();
        for c in &cells {
            let key = key_of(canonical(c.point));
            let distance = (c.cell.direction * radius).distance(eye);
            // over the ground: from the point under the eye
            let across = c.cell.direction.dot(up).clamp(-1.0, 1.0).acos() * radius;
            // each chunk in reach is drawn by one tier: near within the
            // near reach (kept a margin past it), far out to the far reach
            // MEASUREMENT (design 51): `PBD_CITY_ONE_TIER=far|near` draws the
            // city by that tier alone, to compare the two on the same frame
            let one = std::env::var("PBD_CITY_ONE_TIER").ok();
            let near = match one.as_deref() {
                Some("far") => false,
                Some("near") => distance <= FAR_M,
                _ => {
                    distance <= SHOWN_M
                        || (distance <= SHOWN_M + MARGIN_M && city.shown.contains_key(&key))
                }
            };
            let far_shown = city.far_shown.contains_key(&key);
            // the far reach over the ground, not from the eye: coming down
            // on the city, no far chunk enters the set on a line round the
            // eye (design 51); laid ahead, it is there when the eye arrives
            let far = !near && across <= FAR_M + if far_shown { MARGIN_M } else { 0.0 };
            for (tier, shown_in) in [(false, near), (true, far)] {
                let standing = if tier {
                    city.far_shown.contains_key(&key)
                } else {
                    city.shown.contains_key(&key)
                };
                let entry = (
                    distance,
                    tier,
                    key,
                    c.cell.direction,
                    c.neighbor_directions.clone(),
                );
                if shown_in {
                    if tier {
                        far_keys.insert(key);
                    } else {
                        near_keys.insert(key);
                    }
                    if !standing {
                        need.push((tier, key));
                        keep.insert((tier, key));
                        wanted.push(entry);
                    }
                } else if !standing && across <= if tier { FAR_M } else { SHOWN_M } {
                    // laid ahead round the point under the eye
                    keep.insert((tier, key));
                    ahead.push((across, tier, key, entry.3, entry.4));
                }
            }
        }
        let dropped: Vec<Entity> = city
            .cache
            .iter()
            .filter(|(k, _)| !keep.contains(k))
            .map(|(_, &e)| e)
            .collect();
        city.cache.retain(|k, _| keep.contains(k));
        city.laid
            .retain(|(far, key, _)| keep.contains(&(*far, *key)));
        for e in dropped {
            if let Ok(e) = world.get_entity_mut(e) {
                e.despawn();
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        ahead.sort_by(|a, b| a.0.total_cmp(&b.0));
        city.queue = wanted
            .into_iter()
            .chain(ahead)
            .filter(|(_, far, key, _, _)| {
                !city.cache.contains_key(&(*far, *key))
                    && !city.laid.iter().any(|(f, k, _)| (f, k) == (far, key))
            })
            .map(|(_, far, key, c, o)| (far, key, c, o))
            .collect();
        // the set: landed whole when every cut it needs is laid
        city.plan = Some(Plan {
            near: near_keys,
            far: far_keys,
            need,
        });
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

    /// Design 52: the boats and buoys are baked, in their table, each in a
    /// texture with its glow twin and its manifest row, and the parts the
    /// sea's lots name are all there.
    #[test]
    fn the_boats_and_buoys_are_baked() {
        let parts = read_parts().expect("the props and the boats");
        let manifest = include_str!("../../../assets/textures/settlement/manifest.ron");
        for name in ecumenopolis::BOATS.iter().chain(&ecumenopolis::BUOYS) {
            let meshes = parts.get(*name).unwrap_or_else(|| panic!("no {name}"));
            for (mesh, texture) in meshes {
                assert!(!mesh.positions.is_empty() && !mesh.indices.is_empty());
                assert_eq!(mesh.uvs.len(), mesh.positions.len());
                assert!(
                    texture == "metro_boat" || texture == "metro_buoy",
                    "{texture}"
                );
                for t in [texture.clone(), format!("{texture}_glow")] {
                    assert!(
                        manifest.contains(&format!("(name: \"{t}\",")),
                        "{t} has a manifest row"
                    );
                    let path =
                        crate::paths::assets_dir().join(format!("textures/settlement/{t}.png"));
                    assert!(path.exists(), "{}", path.display());
                }
                // the waterline at y = 0: some of it under, most of it over
                let (lo, hi) = mesh
                    .positions
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                        (lo.min(p[1]), hi.max(p[1]))
                    });
                assert!(lo < 0.0 && hi > 1.5 && -lo < hi, "{name}: {lo} to {hi}");
            }
        }
    }

    /// Design 52: what the far sphere's night map holds is the painted
    /// field's mean (its district's palette and level over the city) and
    /// the sea's lights' mean over the sea, in the shaders' own numbers.
    #[test]
    fn the_far_night_is_the_painted_fields() {
        let surface = include_str!("../../../assets/shaders/planet_surface.wgsl");
        let water = include_str!("../../../assets/shaders/water.wgsl");
        let [r, g, b] = FAR_LIGHT_TINT;
        assert!(surface.contains(&format!(
            "const FAR_LIGHT_TINT: vec3<f32> = vec3<f32>({r:.1}, {g:.2}, {b:.2});"
        )));
        assert!(surface.contains(&format!("const FAR_LIGHT_GAIN: f32 = {FAR_LIGHT_GAIN:.1};")));
        assert!(surface.contains(&format!("const CITY_FAR_MEAN: f32 = {CITY_FAR_MEAN:.1};")));
        assert!(surface.contains("CITY_FAR_MEAN*level"));
        assert!(water.contains(&format!(
            "const SEA_LIGHT_SHARE: f32 = {SEA_LIGHT_SHARE:.2};"
        )));
        assert!(water.contains(&format!(
            "const SEA_LIGHT_FAR_MEAN: f32 = {SEA_LIGHT_FAR_MEAN:.2};"
        )));
        for c in SEA_LIGHT_COLOURS {
            let lit = format!("vec3<f32>({:.2}, {:.2}, {:.2})", c[0], c[1], c[2]);
            assert!(water.contains(&lit), "{lit}");
        }
        let cfg = pbd_core::planet_gen::TerrainConfig::METROPOLINE_V5;
        let (mut sea, mut land) = (0, 0);
        for i in 0..400 {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 400.0;
            let r = (1.0 - y * y).sqrt();
            let a = i as f32 * 2.399_963;
            let d = Vec3::new(r * a.cos(), y, r * a.sin());
            let night = far_night(&cfg, d);
            if pbd_core::planet_gen::surface_altitude(&cfg, d) < cfg.sea_level_m {
                sea += 1;
                let k = SEA_FIELD[0] * SEA_LIGHT_SHARE * SEA_LIGHT_FAR_MEAN * 0.25;
                let mean: f32 = SEA_LIGHT_COLOURS.iter().map(|c| c[0]).sum::<f32>() * k;
                assert!((night[0] - mean).abs() < 1e-6, "the sea's lights");
            } else if !pbd_core::rivers::floods(&cfg, d) {
                land += 1;
                let light = ecumenopolis::district_light(d * cfg.radius_m);
                for c in 0..3 {
                    let want = FAR_LIGHT_TINT[c]
                        * light[c]
                        * FAR_LIGHT_GAIN
                        * FAR_FIELD[0]
                        * CITY_FAR_MEAN;
                    assert!((night[c] - want).abs() < 1e-6, "the city's district");
                }
            }
        }
        assert!(sea > 100 && land > 100, "{sea} {land}");
    }

    /// Design 52: a building's windows burn in its district's light,
    /// `pbd_core`'s, on every tier.
    #[test]
    fn a_building_burns_in_its_districts_light() {
        let d = Vec3::new(0.3, 0.8, -0.52).normalize();
        // a building's code is its district's light, to the level's step
        for k in 0..200 {
            let d = (d + Vec3::new(k as f32 * 0.013, -(k as f32) * 0.007, k as f32 * 0.011))
                .normalize();
            let want = ecumenopolis::district_light(d * 9_600.0);
            let got = district_glow(district_code(d, 9_600.0) + 0.37);
            for c in 0..3 {
                assert!((want[c] - got[c]).abs() < 0.03 * 1.9, "{want:?} {got:?}");
            }
        }
        // a part's own u (well within half a step) changes no code: every
        // baked part's u is
        for (name, meshes) in read_parts().expect("the parts") {
            for (mesh, _) in meshes {
                let most = mesh.uvs.iter().map(|uv| uv[0].abs()).fold(0.0, f32::max);
                assert!(most < DISTRICT_U * 0.4, "{name}: u to {most}");
            }
        }
        assert_eq!(district_glow(0.0), [1.0; 3]);
        assert_eq!(district_glow(-31.0), [1.0; 3]);
        assert_eq!(
            district_glow(DISTRICT_U * 5.0 + 31.0),
            district_glow(DISTRICT_U * 5.0 - 31.0)
        );
        // and the shader reads it the same
        let field = include_str!("../../../assets/shaders/field_lit.wgsl");
        assert!(field.contains(&format!("const DISTRICT_U: f32 = {DISTRICT_U:.1};")));
        assert!(field.contains(&format!("const DISTRICT_LEVELS: i32 = {DISTRICT_LEVELS};")));
        for c in ecumenopolis::DISTRICT_PALETTE {
            let lit = format!("vec3<f32>({:.2}, {:.2}, {:.2})", c[0], c[1], c[2]);
            assert!(field.contains(&lit), "{lit}");
        }
        assert!(
            field
                .contains("glow = pbr_input.material.emissive.rgb * glow_tint * (1.0 - daylight);")
        );
    }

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
                (Quat::IDENTITY, Vec3::ZERO),
                NO_TINT,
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
                (Quat::IDENTITY, Vec3::ZERO),
                NO_TINT,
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
            let r = (proto.k as f32 + 0.5) * BAKED_CELL_M;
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
                (Quat::IDENTITY, Vec3::ZERO),
                NO_TINT,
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

    /// A world with what landing a set needs: the mesh and material stores
    /// and the city, its one material already made (no asset server here).
    fn landing_world() -> World {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let mut city = City::default();
        city.materials.insert("metro_hab".to_string(), material);
        world.insert_resource(city);
        world
    }

    /// One building's silhouette as a cut.
    fn one_cut() -> Cut {
        let b = Building {
            lot: 0,
            direction: Vec3::Y,
            proto: 0,
            base_m: 0.0,
            drop_m: 2.0,
            axis: Vec3::X,
            cell_m: BAKED_CELL_M,
        };
        let mut bufs = BTreeMap::new();
        let mut roofs = Buf::default();
        far_silhouette(
            &mut bufs,
            &mut roofs,
            PROTOTYPES[0],
            &b,
            (Quat::IDENTITY, Vec3::ZERO),
            NO_TINT,
        );
        let hab = bufs.remove("metro_hab").expect("a hab's walls");
        Cut {
            centre: Vec3::Y,
            bufs: BTreeMap::from([("metro_hab".to_string(), hab)]),
            buildings: 1,
            spire: None,
            took_ms: 0,
        }
    }

    /// Design 51: a set lands whole, as the terrain's sets carry the trees.
    /// Nothing lands while any of it is still being laid; when the last is
    /// laid every cut lands in the one call, the near chunk over the far
    /// silhouettes in its place by a cross-fade at its start, the chunk
    /// with nothing under it fading in from nothing, and the chunk the set
    /// no longer holds fading out with them.
    #[test]
    fn a_set_lands_whole() {
        let mut world = landing_world();
        let (a, b, c) = ((0, 1, 1), (0, 1, 2), (0, 1, 3));
        // the set before: far silhouettes at `a` and `c`
        let far_a = spawn_chunk(&mut world, one_cut(), false);
        let far_c = spawn_chunk(&mut world, one_cut(), false);
        // `a` still fading in: its near chunk waits for a later set
        {
            let mut city = world.resource_mut::<City>();
            city.far_shown.insert(a, far_a);
        }
        let staged = stage(&mut world, one_cut());
        world
            .resource_mut::<City>()
            .cache
            .insert((false, a), staged);
        land(
            &mut world,
            Plan {
                near: [a].into(),
                far: Default::default(),
                need: vec![(false, a)],
            },
        );
        {
            let city = world.resource::<City>();
            assert!(
                !city.shown.contains_key(&a),
                "no hand-over from a chunk half in"
            );
            assert_eq!(city.far_shown.get(&a), Some(&far_a), "the far one stays");
            assert!(city.cache.contains_key(&(false, a)), "its near cut is kept");
        }
        // drawn whole now, as the set before stands
        for e in [far_a, far_c] {
            world.entity_mut(e).insert(Faded(0.0));
        }
        let staged_b = stage(&mut world, one_cut());
        {
            let mut city = world.resource_mut::<City>();
            city.far_shown.insert(a, far_a);
            city.far_shown.insert(c, far_c);
            // the next: `a` near, `b` far, `c` out of reach; `b` still laying
            city.plan = Some(Plan {
                near: [a].into(),
                far: [b].into(),
                need: vec![(false, a), (true, b)],
            });
            assert!(!city.ready(), "a set with a cut still to lay does not land");
            city.cache.insert((true, b), staged_b);
            assert!(city.ready());
        }
        let plan = world.resource_mut::<City>().plan.take().unwrap();
        land(&mut world, plan);
        let city = world.resource::<City>();
        let (near_a, far_b) = (city.shown[&a], city.far_shown[&b]);
        assert!(!city.far_shown.contains_key(&a) && !city.far_shown.contains_key(&c));
        assert_eq!(city.swaps.len(), 1);
        assert_eq!(
            (city.swaps[0].coming, city.swaps[0].leaving),
            (near_a, far_a)
        );
        // the near chunk comes in hidden over the far one, which stands whole
        assert_eq!(world.get::<Faded>(near_a).map(|f| f.0), Some(1.0));
        assert_eq!(world.get::<Faded>(far_a).map(|f| f.0), Some(0.0));
        assert!(world.get::<ChunkRoot>(far_a).is_some_and(|r| r.swapping));
        // `b` fades in from nothing, `c` fades out, both on the landing's clock
        assert_eq!(world.get::<Faded>(far_b).map(|f| f.0), Some(1.0));
        assert!(world.get::<ChunkRoot>(far_c).is_some_and(|r| r.leaving));
    }

    /// Design 51: a hand-over is never a hole. The coming chunk is spawned
    /// hidden (never drawn whole on its first frame over the one it
    /// replaces), and at every moment of the hand-over one of the two is
    /// drawn whole: the coming one fades in over the first half, the leaving
    /// one fades out over the second.
    #[test]
    fn a_hand_over_is_never_a_hole() {
        let mut world = landing_world();
        let coming = spawn_chunk(&mut world, one_cut(), true);
        assert_eq!(world.get::<Faded>(coming).map(|f| f.0), Some(1.0));
        assert_eq!(hand_over(0.0), (1.0, 0.0));
        assert_eq!(hand_over(1.0), (0.0, 1.0));
        let mut last = (1.0, 0.0);
        for i in 0..=100 {
            let (c, l) = hand_over(i as f32 / 100.0);
            assert!(c == 0.0 || l == 0.0, "one whole at {i}%: {c} {l}");
            assert!(c <= last.0 && l >= last.1, "it only goes one way");
            last = (c, l);
        }
    }

    /// Design 51: a far silhouette covers the ground its building does: its
    /// roof is the baked roof's area within a tenth, so from above the far
    /// city is as much roof and as little street as the near one.
    #[test]
    fn a_far_roof_is_its_bakes_size() {
        let parts = read_parts().expect("metropoline_props");
        let area = |positions: &[[f32; 3]], indices: &[u32]| -> f32 {
            indices
                .chunks(3)
                .map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[t[k] as usize]));
                    (b - a).cross(c - a).length() * 0.5
                })
                .sum()
        };
        for (i, proto) in PROTOTYPES.iter().enumerate() {
            if proto.kind == ecumenopolis::Kind::Spire {
                continue; // its top is a needle, no roof
            }
            let near: f32 = parts[proto.name]
                .iter()
                .filter(|(_, t)| t == "metro_roof")
                .map(|(m, _)| area(&m.positions, &m.indices))
                .sum();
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
                (Quat::IDENTITY, Vec3::ZERO),
                NO_TINT,
            );
            let far = area(&roofs.positions, &roofs.indices);
            assert!(
                (far / near - 1.0).abs() < 0.1,
                "{}: far roof {far:.0} m2, near {near:.0}",
                proto.name
            );
        }
    }
}
