//! Early automation drawn and handled (`early-automation` design 10, 14,
//! 16.4): the baked pieces standing in their cells, the noria's wheel
//! turning, the goods on the chutes and belts and the boats in the
//! aqueducts drawn as one batch, an aqueduct's water as one mesh a run, F
//! at a store, a lever or a gate, and the station panel's "Run on its own".
//!
//! The models are `assets/models/props/automation_props.glb`
//! (`tools/art/automation_props.py`): loaded once, never built here. What
//! is made here spans points or carries water (CLAUDE.md, "Models are
//! baked"): the aqueduct's water, and the batch of goods and boats, whose
//! baked meshes are only placed. Everything stands under a root with
//! `LitByField` and `LitLikeTerrain`, so it is lit as the ground under it.

use super::menu::Screen;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_app::automation::{AutomationNow, settings};
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetFine, planet_radius};
use pbd_app::power::material_at;
use pbd_app::saves::WorldSave;
use pbd_core::automation::{self as auto, Kind, Placed};
use pbd_core::column;
use pbd_core::locale::tr;
use std::collections::BTreeMap;

/// The 3D cameras a drawing system projects from.
type EyeCameras<'w, 's> =
    Query<'w, 's, (&'static GlobalTransform, &'static Camera), With<Camera3d>>;
/// A straight piece of a drawn run, from and to.
type Segment = (Vec3, Vec3);
/// A drawn triangle's three corners.
type Triangle = (Vec3, Vec3, Vec3);

const PROPS: &[u8] = include_bytes!("../../../../assets/models/props/automation_props.glb");
const PROPS_RON: &str = include_str!("../../../../assets/models/props/automation_props.ron");

/// How far from the eye the pieces, their goods and boats are drawn, m.
const SHOWN_M: f32 = 96.0;
/// How long a piece fades in or out, s.
const FADE_S: f32 = 0.6;
/// The noria's turn while its river runs, rad/s.
const WHEEL_RAD_S: f32 = 0.7;
/// Where the noria's axle is on its frame (`tools/art/automation_props.py`).
const AXLE: Vec3 = Vec3::new(0.0, 1.9, 0.0);
/// How far the goods on a chute fall, s, and how fast a belt carries, m/s.
const CHUTE_S: f32 = 1.0;
const BELT_M_S: f32 = 0.5;
/// A bin's lip and a hopper's mouth over their feet, m.
const LIP_M: f32 = 0.75;
/// How high the water stands over a channel's bed, m.
const WATER_M: f32 = 0.06;

/// One baked mesh's row in `automation_props.ron`.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PropRow {
    pub model: String,
    pub part: String,
    pub texture: String,
}

/// The committed bake: each mesh with its row.
pub fn committed() -> Result<Vec<(pbd_app::models::BakeMesh, PropRow)>, String> {
    let rows: Vec<PropRow> = ron::from_str(PROPS_RON).map_err(|e| e.to_string())?;
    let meshes = pbd_app::models::read_glb(PROPS)?;
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("automation_props.glb: no mesh {}", row.model))?;
            Ok((mesh, row))
        })
        .collect()
}

/// The part a piece is drawn as, and the part that turns on it.
fn parts_of(kind: Kind) -> (&'static str, Option<&'static str>) {
    match kind {
        Kind::Hopper => ("hopper", None),
        Kind::Bin => ("bin", None),
        Kind::Chute => ("chute", None),
        Kind::Noria => ("noria", Some("noria_wheel")),
        Kind::Flume => ("flume", None),
        Kind::FeedHopper => ("feed_hopper", None),
        Kind::FishTrap => ("fish_trap", None),
        Kind::DaylightSwitch => ("daylight_switch", None),
        Kind::Lever => ("lever", None),
        Kind::Fence => ("electric_fence", None),
        Kind::Belt => ("belt", None),
        Kind::BeltDrive => ("belt_drive", None),
        Kind::Loader => ("aqueduct_loader", None),
        Kind::Unloader => ("aqueduct_unloader", None),
        Kind::Gate => ("aqueduct_gate", None),
    }
}

/// A part's meshes, each with its material.
type Part = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

/// The bake loaded once, and the batch's and the water's materials.
#[derive(Resource, Default)]
pub struct AutoLooks {
    parts: BTreeMap<String, Part>,
    /// The boat's and a sack's baked vertices, for the batch.
    boat: Option<pbd_app::models::BakeMesh>,
    batch_material: Handle<StandardMaterial>,
    water: Handle<StandardMaterial>,
    /// The belts' material, whose slats scroll while a belt runs.
    belt: Handle<StandardMaterial>,
}

pub fn load_looks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
) {
    let baked = committed().unwrap_or_else(|e| panic!("automation_props: {e}"));
    let mut textures: BTreeMap<String, Handle<StandardMaterial>> = BTreeMap::new();
    let mut material_of = |name: &str, materials: &mut Assets<StandardMaterial>| {
        textures
            .entry(name.to_string())
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(pbd_app::towns::texture(&assets, name)),
                    perceptual_roughness: if name == "iron" { 0.6 } else { 0.92 },
                    ..default()
                })
            })
            .clone()
    };
    let belt = materials.add(StandardMaterial {
        base_color_texture: Some(pbd_app::towns::texture(&assets, "rope")),
        perceptual_roughness: 0.95,
        ..default()
    });
    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    let mut boat = None;
    for (mesh, row) in baked {
        if row.model == "aqueduct_boat" {
            boat = Some(mesh.clone());
        }
        let handle = meshes.add(mesh.to_mesh());
        let material = if row.model == "belt" {
            belt.clone()
        } else {
            material_of(&row.texture, &mut materials)
        };
        parts.entry(row.part).or_default().push((handle, material));
    }
    let batch_material = material_of("plank", &mut materials);
    let water = materials.add(StandardMaterial {
        base_color_texture: Some(pbd_app::towns::texture(&assets, "still_water")),
        base_color: Color::srgba(0.55, 0.7, 0.8, 0.82),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.15,
        ..default()
    });
    commands.insert_resource(AutoLooks {
        parts,
        boat,
        batch_material,
        water,
        belt,
    });
}

/// A piece drawn.
#[derive(Component)]
pub struct AutoView {
    pub id: u64,
    pub leaving: bool,
}

/// A noria's wheel and its angle.
#[derive(Component)]
pub struct Wheel {
    pub angle: f32,
}

/// The one batch of goods and boats in transit (design 10).
#[derive(Component)]
pub struct TransitBatch;

/// An aqueduct's water: its site and what it was built from.
#[derive(Component)]
pub struct AqueductWater {
    pub site: u64,
    pub key: (u16, usize),
}

/// A cell's up and its foot at `layer`, planet-local, from the fine set.
fn foot(fine: &PlanetFine, cell: u32, layer: u16) -> Option<(Vec3, Vec3)> {
    let index = fine.set.finest_index_of(cell)?;
    let record = fine.set.finest_records().get(index)?;
    let up = Vec3::from_slice(&record.direction_height[..3]).try_normalize()?;
    Some((
        up,
        up * (planet_radius() + column::layer_altitude(usize::from(layer))),
    ))
}

/// The rotation a piece stands at: up along its cell's, turned toward
/// `toward` when it has one (a chute to its hopper), else by its cell.
fn standing(up: Vec3, toward: Option<Vec3>, cell: u32) -> Quat {
    let base = Quat::from_rotation_arc(Vec3::Y, up);
    let turn = match toward {
        Some(t) => {
            let local = base.inverse() * t;
            local.x.atan2(local.z)
        }
        None => (cell % 6) as f32 * std::f32::consts::FRAC_PI_3,
    };
    base * Quat::from_rotation_y(turn)
}

fn eye_of(
    cameras: &Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<&pbd_app::planet::PlanetRenderFrame>,
) -> Option<Vec3> {
    cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame, t.translation()))
}

/// Keep the drawn pieces in step with the pieces near the eye; fade what
/// comes and goes.
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<AutoLooks>>,
    now: Res<AutomationNow>,
    fine: Option<Res<PlanetFine>>,
    save: Res<WorldSave>,
    (cameras, frame, time): (
        EyeCameras,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
        Res<Time>,
    ),
    mut views: Query<(Entity, &mut AutoView, &mut Faded)>,
    mut since: Local<f32>,
) {
    let (Some(looks), Some(fine)) = (looks, fine) else {
        return;
    };
    let dt = time.delta_secs();
    let step = dt / FADE_S;
    for (entity, view, mut faded) in &mut views {
        let goal = if view.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if view.leaving && faded.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    *since += dt;
    if *since < 0.25 {
        return;
    }
    *since = 0.0;
    let Some(eye) = eye_of(&cameras, frame.as_deref()) else {
        return;
    };
    let drawn = |p: Vec3| pbd_app::render_origin::drawn_of(frame.as_deref(), p);
    let mut wanted: BTreeMap<u64, (Placed, Vec3, Vec3)> = BTreeMap::new();
    for p in &now.pieces {
        if material_at(&save, p.cell, p.layer) != Some(p.kind.material()) {
            continue;
        }
        let Some((up, at)) = foot(&fine, p.cell, p.layer) else {
            continue;
        };
        if at.distance(eye) <= SHOWN_M {
            wanted.insert(p.id, (*p, up, at));
        }
    }
    for (_, mut view, _) in &mut views {
        if !view.leaving && wanted.remove(&view.id).is_none() {
            view.leaving = true;
        }
    }
    for (id, (p, up, at)) in wanted {
        let (part, turning) = parts_of(p.kind);
        // A chute faces the hopper it pours into.
        let toward = now
            .layout
            .chutes
            .iter()
            .find(|l| l.via == id)
            .and_then(|l| {
                let (c, layer) = ((l.to >> 16) as u32, (l.to & 0xffff) as u16);
                foot(&fine, c, layer).map(|(_, to)| to - at)
            });
        let rotation = standing(up, toward, p.cell);
        commands
            .spawn((
                Transform::from_translation(drawn(at)).with_rotation(rotation),
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                AutoView { id, leaving: false },
            ))
            .with_children(|block| {
                for (mesh, material) in looks.parts.get(part).into_iter().flatten() {
                    block.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
                if let Some(turn) = turning {
                    block
                        .spawn((
                            Transform::from_translation(AXLE),
                            Visibility::default(),
                            Wheel { angle: 0.0 },
                        ))
                        .with_children(|pivot| {
                            for (mesh, material) in looks.parts.get(turn).into_iter().flatten() {
                                pivot.spawn((
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(material.clone()),
                                ));
                            }
                        });
                }
            });
    }
}

/// Turn each noria's wheel while its river runs it, and scroll the belts'
/// slats while one carries (design 17: a texture scroll, never a mesh
/// rewrite). Cosmetic: the settle decides what moves.
pub fn turn(
    now: Res<AutomationNow>,
    time: Res<Time>,
    looks: Option<Res<AutoLooks>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wheels: Query<(&mut Wheel, &mut Transform)>,
    mut slats: Local<f32>,
) {
    let dt = time.delta_secs();
    let running = !now.watered.is_empty();
    for (mut wheel, mut transform) in &mut wheels {
        if running {
            wheel.angle = (wheel.angle + WHEEL_RAD_S * dt) % std::f32::consts::TAU;
        }
        transform.rotation = Quat::from_rotation_x(wheel.angle);
    }
    let belts_run = now.layout.belts.iter().any(|r| {
        r.link
            .as_ref()
            .is_some_and(|l| now.flowing.get(&l.via).is_some_and(|f| f.0 > 0.0))
    });
    if belts_run
        && let Some(looks) = looks
        && let Some(m) = materials.get_mut(&looks.belt)
    {
        *slats = (*slats + dt * BELT_M_S) % 1.0;
        m.uv_transform = bevy::math::Affine2::from_translation(Vec2::new(0.0, *slats));
    }
}

/// Where goods and boats are now, planet-local, with each one's up: the
/// goods falling down the chutes and riding the belts at the rate their
/// last settle moved them, the boats in each channel at their settled
/// place and the flow since.
pub fn in_transit(
    now: &AutomationNow,
    fine: &PlanetFine,
    clock_s: f64,
    t: f32,
) -> (Vec<Segment>, Vec<Triangle>) {
    let at_id = |id: u64, up_m: f32| -> Option<(Vec3, Vec3)> {
        let (cell, layer) = ((id >> 16) as u32, (id & 0xffff) as u16);
        let (up, foot) = foot(fine, cell, layer)?;
        Some((up, foot + up * up_m))
    };
    let mut goods = Vec::new();
    for l in &now.layout.chutes {
        let Some(&(rate, _)) = now.flowing.get(&l.via).filter(|f| f.0 > 0.0) else {
            continue;
        };
        let (Some((up, a)), Some((_, b))) = (at_id(l.from, LIP_M), at_id(l.to, LIP_M)) else {
            continue;
        };
        let n = (rate * CHUTE_S).ceil().max(1.0) as usize;
        for k in 0..n {
            let s = ((t / CHUTE_S) + k as f32 / n as f32).fract();
            goods.push((a.lerp(b, s), up));
        }
    }
    for run in &now.layout.belts {
        let Some(l) = run.link.as_ref() else {
            continue;
        };
        let Some(&(rate, _)) = now.flowing.get(&l.via).filter(|f| f.0 > 0.0) else {
            continue;
        };
        let points: Vec<(Vec3, Vec3)> = run.cells.iter().filter_map(|&c| at_id(c, 0.5)).collect();
        if points.len() < 2 {
            continue;
        }
        let len: f32 = points.windows(2).map(|w| w[0].1.distance(w[1].1)).sum();
        let n = ((len / BELT_M_S) * rate).ceil().max(1.0) as usize;
        for k in 0..n {
            let s = ((t * BELT_M_S / len.max(0.1)) + k as f32 / n as f32).fract() * len;
            let mut left = s;
            for w in points.windows(2) {
                let d = w[0].1.distance(w[1].1);
                if left <= d {
                    goods.push((w[0].1.lerp(w[1].1, left / d.max(1e-3)), w[0].0));
                    break;
                }
                left -= d;
            }
        }
    }
    let s = settings();
    let mut boats = Vec::new();
    for a in now.aqueducts.values() {
        let points: Vec<(Vec3, Vec3)> = a
            .cuts
            .iter()
            .filter_map(|c| {
                let (up, foot) = foot(fine, c.cell, c.bed + 1)?;
                Some((up, foot + up * WATER_M))
            })
            .collect();
        if points.len() != a.cuts.len() || points.is_empty() {
            continue;
        }
        for b in &a.boats {
            let at = auto::aqueduct::boat_at(&s.aqueduct, b.at, clock_s - a.settled_s, a.wet)
                .clamp(0.0, (points.len() - 1) as f32);
            let i = (at.floor() as usize).min(points.len() - 1);
            let j = (i + 1).min(points.len() - 1);
            let f = at - i as f32;
            let p = points[i].1.lerp(points[j].1, f);
            let ahead = (points[j].1 - points[i].1).normalize_or(Vec3::Z);
            boats.push((p, points[i].0, ahead));
        }
    }
    (goods, boats)
}

/// The batch's mesh: the baked boat at each boat, and a small one at each
/// good (a crate of its planks), all in one buffer, one draw (design 10).
fn batch_mesh(
    boat: &pbd_app::models::BakeMesh,
    goods: &[(Vec3, Vec3)],
    boats: &[(Vec3, Vec3, Vec3)],
    origin: Vec3,
) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut place = |at: Vec3, up: Vec3, ahead: Vec3, scale: f32| {
        let right = up.cross(ahead).normalize_or(Vec3::X);
        let front = right.cross(up).normalize_or(Vec3::Z);
        let m = Mat3::from_cols(right, up, front);
        let base = positions.len() as u32;
        for (p, n) in boat.positions.iter().zip(&boat.normals) {
            positions.push((at - origin + m * (Vec3::from_array(*p) * scale)).to_array());
            normals.push((m * Vec3::from_array(*n)).to_array());
        }
        uvs.extend(boat.uvs.iter().copied());
        indices.extend(boat.indices.iter().map(|i| base + i));
    };
    for &(at, up, ahead) in boats {
        place(at, up, ahead, 1.0);
    }
    for &(at, up) in goods {
        place(at, up, up.any_orthonormal_vector(), 0.3);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// The one transit batch, rebuilt each frame from the settled rates: one
/// entity, one mesh, however many goods and boats (design 10).
#[allow(clippy::too_many_arguments)]
pub fn draw_transit(
    mut commands: Commands,
    looks: Option<Res<AutoLooks>>,
    now: Res<AutomationNow>,
    fine: Option<Res<PlanetFine>>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    time: Res<Time>,
    (cameras, frame): (EyeCameras, Option<Res<pbd_app::planet::PlanetRenderFrame>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut batch: Query<(&mut Mesh3d, &mut Transform, &mut Visibility), With<TransitBatch>>,
) {
    let (Some(looks), Some(fine), Some(sun)) = (looks, fine, sun) else {
        return;
    };
    let Some(boat) = looks.boat.as_ref() else {
        return;
    };
    let Some(eye) = eye_of(&cameras, frame.as_deref()) else {
        return;
    };
    let (mut goods, mut boats) = in_transit(&now, &fine, sun.clock.seconds, time.elapsed_secs());
    goods.retain(|(p, _)| p.distance(eye) <= SHOWN_M);
    boats.retain(|(p, _, _)| p.distance(eye) <= SHOWN_M);
    let origin = goods
        .first()
        .map(|g| g.0)
        .or(boats.first().map(|b| b.0))
        .unwrap_or(eye);
    let mesh = batch_mesh(boat, &goods, &boats, origin);
    let drawn = pbd_app::render_origin::drawn_of(frame.as_deref(), origin);
    let shown = if goods.is_empty() && boats.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    match batch.single_mut() {
        Ok((mut handle, mut transform, mut vis)) => {
            if let Some(m) = meshes.get_mut(&handle.0) {
                *m = mesh;
            } else {
                handle.0 = meshes.add(mesh);
            }
            transform.translation = drawn;
            if *vis != shown {
                *vis = shown;
            }
        }
        Err(_) => {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(looks.batch_material.clone()),
                Transform::from_translation(drawn),
                shown,
                LitByField,
                LitLikeTerrain,
                TransitBatch,
            ));
        }
    }
}

/// An aqueduct's water: a ribbon along its wet cells over the bed, one mesh
/// a run, rebuilt only when the run or how far it is wet changes.
fn water_mesh(points: &[(Vec3, Vec3)], origin: Vec3) -> Mesh {
    let half = 0.42;
    let (mut positions, mut normals, mut uvs, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for (i, &(up, p)) in points.iter().enumerate() {
        let ahead = if i + 1 < points.len() {
            points[i + 1].1 - p
        } else if i > 0 {
            p - points[i - 1].1
        } else {
            up.any_orthonormal_vector()
        };
        let side = up.cross(ahead).normalize_or(Vec3::X) * half;
        for (k, s) in [-1.0f32, 1.0].iter().enumerate() {
            positions.push((p + side * *s - origin).to_array());
            normals.push(up.to_array());
            uvs.push([k as f32, i as f32]);
        }
        if i > 0 {
            let b = (i as u32 - 1) * 2;
            indices.extend([b, b + 2, b + 1, b + 1, b + 2, b + 3]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

#[allow(clippy::too_many_arguments)]
pub fn draw_water(
    mut commands: Commands,
    looks: Option<Res<AutoLooks>>,
    now: Res<AutomationNow>,
    fine: Option<Res<PlanetFine>>,
    frame: Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut waters: Query<(Entity, &mut AqueductWater, &mut Mesh3d, &mut Transform)>,
) {
    let (Some(looks), Some(fine)) = (looks, fine) else {
        return;
    };
    let mut want: BTreeMap<u64, (u16, usize)> = now
        .aqueducts
        .values()
        .filter(|a| a.wet > 0)
        .map(|a| (a.site, (a.wet, a.cuts.len())))
        .collect();
    for (entity, mut water, mut handle, mut transform) in &mut waters {
        match want.remove(&water.site) {
            None => commands.entity(entity).despawn(),
            Some(key) if key == water.key => {
                // Only the render origin may have moved.
                if let Some(a) = now.aqueducts.get(&water.site)
                    && let Some((up, p)) =
                        a.cuts.first().and_then(|c| foot(&fine, c.cell, c.bed + 1))
                {
                    transform.translation =
                        pbd_app::render_origin::drawn_of(frame.as_deref(), p + up * WATER_M);
                }
            }
            Some(key) => {
                water.key = key;
                if let Some((origin, mesh)) = built_water(&now, &fine, water.site) {
                    handle.0 = meshes.add(mesh);
                    transform.translation =
                        pbd_app::render_origin::drawn_of(frame.as_deref(), origin);
                }
            }
        }
    }
    for (site, key) in want {
        let Some((origin, mesh)) = built_water(&now, &fine, site) else {
            continue;
        };
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(looks.water.clone()),
            Transform::from_translation(pbd_app::render_origin::drawn_of(frame.as_deref(), origin)),
            Visibility::default(),
            LitByField,
            LitLikeTerrain,
            AqueductWater { site, key },
        ));
    }
}

fn built_water(now: &AutomationNow, fine: &PlanetFine, site: u64) -> Option<(Vec3, Mesh)> {
    let a = now.aqueducts.get(&site)?;
    let points: Vec<(Vec3, Vec3)> = a
        .cuts
        .iter()
        .take(usize::from(a.wet))
        .filter_map(|c| {
            let (up, p) = foot(fine, c.cell, c.bed + 1)?;
            Some((up, p + up * WATER_M))
        })
        .collect();
    let origin = points.first()?.1;
    Some((origin, water_mesh(&points, origin)))
}

/// F at an automation piece (design 8, A7): a store opens beside the pack
/// (settled first, so what it shows is up to date); a lever or a gate is
/// switched, through the host on a joined game, by the core's rule either
/// way; anything else says what it is doing.
#[allow(clippy::too_many_arguments)]
pub fn use_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    fine: Option<Res<PlanetFine>>,
    mut save: Option<ResMut<WorldSave>>,
    mut now: ResMut<AutomationNow>,
    mut interact: ResMut<Interact>,
    mut open_chest: Option<ResMut<super::pack::OpenChest>>,
) {
    let (Some(save), Some(fine)) = (save.as_deref_mut(), fine) else {
        return;
    };
    let on_foot = walking.is_some_and(|w| w.active && w.captured) && *screen == Screen::Playing;
    if !on_foot {
        return;
    }
    let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), camera.translation());
    let look = camera.forward().as_vec3();
    let reach = 4.0;
    let aimed = now
        .pieces
        .iter()
        .filter_map(|p| {
            let (up, at) = foot(&fine, p.cell, p.layer)?;
            let to = at + up * 0.6 - eye;
            (to.length() <= reach && to.normalize_or_zero().dot(look) > 0.9)
                .then_some((to.length(), *p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, piece)) = aimed else {
        return;
    };
    let name = pbd_core::inventory::material_name(piece.kind.material());
    let line = pbd_app::automation::look_line(&now, save, &piece);
    let store = auto::slots_of(settings(), piece.kind.material()).is_some();
    let switch = matches!(piece.kind, Kind::Lever | Kind::Gate);
    let act = if store {
        Act::OpenBin
    } else if switch {
        if auto::switch_on(&save.records, piece.id) {
            Act::SwitchOff
        } else {
            Act::SwitchOn
        }
    } else {
        Act::Machine
    };
    interact.offer(Offer::new(act, name).with_detail(line));
    if !keys.just_pressed(KeyCode::KeyF)
        || !pbd_app::interact::may(Some(&interact), Reader::Automation)
    {
        return;
    }
    if store {
        // Opening a piece settles its chain first (design 8).
        now.settle_now(piece.id);
        if let Some(open) = open_chest.as_deref_mut() {
            open.0 = Some((piece.cell, piece.layer));
            *screen = Screen::Pack;
            info!(
                "AUTO_OPEN {:?} at cell {} layer {}",
                piece.kind, piece.cell, piece.layer
            );
        }
        return;
    }
    if !switch {
        return;
    }
    let on = !auto::switch_on(&save.records, piece.id);
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::Lever {
            cell: piece.cell,
            layer: piece.layer,
            on,
        });
        return;
    }
    match auto::set_switch(piece.kind.material(), piece.cell, piece.layer, on) {
        Ok(record) => {
            if save
                .store(&pbd_core::records::Author::Player(0), vec![record])
                .is_some()
            {
                save.note_record_kinds(&[(auto::SWITCH_KIND, auto::SWITCH_SCHEMA)]);
                info!(
                    "AUTO switch at cell {} {}",
                    piece.cell,
                    if on { "on" } else { "off" }
                );
            }
        }
        Err(why) => info!("AUTO switch refused: {why:?}"),
    }
}

/// The station panel's "Run on its own" (design 6): a powered station's
/// plaque, pressed, sets its standing order to the picked recipe, or takes
/// it off; through the host on a joined game.
#[derive(Component)]
pub struct RunButton(pub &'static str);
#[derive(Component)]
pub struct RunLabel(pub &'static str);

/// Spawn the plaque in a station's panel (called from `craft`).
pub fn spawn_run_button(
    panel: &mut ChildSpawnerCommands,
    kit: &pbd_app::ui_kit::UiKit,
    station: &'static str,
) {
    panel
        .spawn((
            pbd_app::ui_kit::plaque(kit, pbd_app::ui_kit::Set::Stone, super::craft::CRAFT_PLAQUE),
            RunButton(station),
        ))
        .with_children(|p| {
            p.spawn((
                pbd_app::ui_kit::plaque_label(
                    pbd_app::ui_kit::Set::Stone,
                    tr("automation.run_on_its_own"),
                ),
                RunLabel(station),
            ));
        });
}

#[allow(clippy::too_many_arguments)]
pub fn run_button(
    screen: Res<Screen>,
    at: Res<super::farm::StationAt>,
    recipes: Res<pbd_app::config::Recipes>,
    pick: Res<super::craft::CraftPick>,
    mut save: ResMut<WorldSave>,
    buttons: Query<(&Interaction, &RunButton), Changed<Interaction>>,
    mut labels: Query<(&RunLabel, &mut pbd_app::ui_kit::KitText)>,
) {
    if *screen != Screen::Forge {
        return;
    }
    let Some((cell, layer)) = at.0 else {
        return;
    };
    let id = pbd_core::station::record_id(cell, layer);
    let order = auto::order_of(&save.records, id);
    for (label, mut text) in &mut labels {
        let want = if order.is_some() && label.0 != "hand" {
            tr("automation.stop_running")
        } else {
            tr("automation.run_on_its_own")
        };
        if text.text != want {
            text.text = want;
        }
    }
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let picked = recipes.0.at(button.0).nth(pick.bench).cloned();
        let next = if order.is_some() { None } else { picked };
        let material = material_at(&save, cell, layer).unwrap_or(pbd_core::terrain::Material::Air);
        if save.joined() {
            save.send_request(pbd_core::net::protocol::Request::Order {
                cell,
                layer,
                recipe: next
                    .as_ref()
                    .map_or(0, |r| pbd_core::net::protocol::recipe_hash(&r.code)),
            });
            continue;
        }
        match auto::set_order(material, cell, layer, next.as_ref()) {
            Ok(record) => {
                if save
                    .store(&pbd_core::records::Author::Player(0), vec![record])
                    .is_some()
                {
                    save.note_record_kinds(&[(auto::ORDER_KIND, auto::ORDER_SCHEMA)]);
                    info!("AUTO order at cell {cell}: {:?}", next.map(|r| r.code));
                }
            }
            Err(why) => info!("AUTO order refused: {why:?}"),
        }
    }
}

/// Early automation's systems (`early-automation` tasks 3.1 to 3.5).
pub fn plugin(app: &mut App) {
    app.add_plugins(pbd_app::automation::plugin)
        .add_systems(PostStartup, load_looks)
        .add_systems(
            Update,
            (
                show.run_if(resource_exists::<WorldSave>),
                turn,
                draw_transit.run_if(resource_exists::<WorldSave>),
                draw_water.run_if(resource_exists::<WorldSave>),
                use_key.run_if(resource_exists::<PlanetFine>),
                run_button.run_if(resource_exists::<WorldSave>),
            )
                .chain()
                .after(pbd_app::automation::settle),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": every
    /// part the game draws is in the committed bake, in a settlement
    /// texture that exists, with its texture coordinates; the round bodies
    /// are shaded smooth.
    #[test]
    fn the_automation_models_are_baked_textured_and_smooth() {
        let baked = committed().unwrap();
        for k in Kind::ALL {
            let (part, turning) = parts_of(k);
            for p in [Some(part), turning].into_iter().flatten() {
                assert!(baked.iter().any(|(_, r)| r.part == p), "{p} is baked");
            }
        }
        assert!(baked.iter().any(|(_, r)| r.model == "aqueduct_boat"));
        for (mesh, row) in &baked {
            let tex = pbd_app::paths::assets_dir()
                .join("textures/settlement")
                .join(format!("{}.png", row.texture));
            assert!(tex.exists(), "{}: {}", row.model, tex.display());
            assert_eq!(
                mesh.uvs.len(),
                mesh.positions.len(),
                "{} is textured",
                row.model
            );
        }
        for name in [
            "hopper",
            "noria_wheel",
            "fish_trap",
            "aqueduct_boat",
            "belt_drive",
        ] {
            let (mesh, _) = baked.iter().find(|(_, r)| r.model == name).unwrap();
            let round = mesh
                .normals
                .iter()
                .filter(|n| n.iter().filter(|c| c.abs() > 0.999).count() == 0)
                .count();
            assert!(round * 3 > mesh.normals.len(), "{name} is smooth-shaded");
        }
    }

    /// Task 3.4: a chute moving 2 items a second for a minute and an
    /// aqueduct floating a boat every 4 s add no entities: the goods and
    /// the boats are one batch's vertices.
    #[test]
    fn goods_and_boats_in_transit_add_no_entities() {
        let baked = committed().unwrap();
        let boat = baked
            .iter()
            .find(|(_, r)| r.model == "aqueduct_boat")
            .unwrap()
            .0
            .clone();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::asset::AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>();
        let world = app.world_mut();
        let before = world.entities().len();
        let mut handle: Option<Handle<Mesh>> = None;
        for second in 0..60 {
            let goods: Vec<(Vec3, Vec3)> = (0..2)
                .map(|k| (Vec3::new(second as f32, k as f32, 0.0), Vec3::Y))
                .collect();
            let boats: Vec<(Vec3, Vec3, Vec3)> = (0..(second / 4 + 1))
                .map(|k| (Vec3::new(0.0, 0.0, k as f32), Vec3::Y, Vec3::Z))
                .collect();
            let mesh = batch_mesh(&boat, &goods, &boats, Vec3::ZERO);
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            match &handle {
                Some(h) => {
                    *meshes.get_mut(h).unwrap() = mesh;
                }
                None => handle = Some(meshes.add(mesh)),
            }
        }
        assert_eq!(world.entities().len(), before, "no entity per good or boat");
        let meshes = world.resource::<Assets<Mesh>>();
        let mesh = meshes.get(handle.as_ref().unwrap()).unwrap();
        let n = mesh.count_vertices();
        assert_eq!(
            n,
            boat.positions.len() * (2 + 15),
            "one batch: 2 goods, 15 boats"
        );
    }
}
