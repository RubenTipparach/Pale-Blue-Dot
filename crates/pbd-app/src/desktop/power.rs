//! Early power drawn and handled (`early-power` design 13.7): the baked
//! mills, poles, lamps, stove and boiler standing in their cells, the wire
//! between joined poles, the sails and the wheel turning at their share,
//! and F at a water mill's sluice.
//!
//! The models are `assets/models/props/power_props.glb`
//! (`tools/art/power_props.py`): loaded once, never built here. The wire
//! spans two points, so it is the one mesh made here. Everything stands
//! under a root with `LitByField` and `LitLikeTerrain`, so it is lit as the
//! ground under it is.

use super::menu::Screen;
use bevy::prelude::*;
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetFine, planet_radius};
use pbd_app::power::{PowerNow, material_at, settings};
use pbd_app::saves::WorldSave;
use pbd_core::column;
use pbd_core::locale::tr;
use pbd_core::power::{self, Node, NodeKind};
use pbd_core::terrain::Material;
use std::collections::{BTreeMap, BTreeSet};

const POWER_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");
const POWER_PROPS_RON: &str = include_str!("../../../../assets/models/props/power_props.ron");
/// Shaft power's models (`tools/art/shaft_props.py`, design 15.3, 16.2).
const SHAFT_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/shaft_props.glb");
const SHAFT_PROPS_RON: &str = include_str!("../../../../assets/models/props/shaft_props.ron");
/// A shaft's axis over the foot of its block, and half the length it is
/// baked at, m (`tools/art/shaft_props.py`).
const SHAFT_Y: f32 = 0.42;
const SHAFT_BAKED_M: f32 = 2.84;
/// Where a shaft's saddle stands in a gearbox, from its centre, m.
const SEAT_M: f32 = 0.98;
/// A crown wheel's turn at a network's full speed, rad/s; a pinion and a
/// shaft turn three times as fast, by their cogs (36 and 12).
const CROWN_RAD_S: f32 = 0.8;
const GEAR_RATIO: f32 = 3.0;
/// Half a pinion's pitch: a pinion sits half a cog out of step with the
/// crown, so each cog meets a gap.
const PINION_PHASE: f32 = std::f32::consts::PI / 12.0;

/// How far from the eye the power blocks and the wire are drawn, m.
const SHOWN_M: f32 = 96.0;
/// How long a piece fades in or out, s.
const FADE_S: f32 = 0.6;
/// The sails' turn at full wind, rad/s, and the wheel's at full flow.
const SAILS_RAD_S: f32 = 0.9;
const WHEEL_RAD_S: f32 = 1.3;
/// A motor's pulley at full share, rad/s; the bellows rock at its sine.
const FIT_RAD_S: f32 = 6.0;
/// Where the sails' hub is on the windmill, and the wheel's axle on the
/// mill house, in the model's frame (`tools/art/power_props.py`).
const HUB: Vec3 = Vec3::new(0.0, 4.1, 1.05);
const AXLE: Vec3 = Vec3::new(1.8, 0.9, 0.0);
/// The wire's height on a pole, m above its foot, and on the others.
const POLE_TOP_M: f32 = 3.9;

/// One baked mesh's row in `power_props.ron`.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PropRow {
    pub model: String,
    pub part: String,
    pub texture: String,
}

/// The committed bake: each mesh with its row.
pub fn committed() -> Result<Vec<(pbd_app::models::BakeMesh, PropRow)>, String> {
    let mut all = Vec::new();
    for (name, table, glb) in [
        ("power_props.glb", POWER_PROPS_RON, POWER_PROPS),
        ("shaft_props.glb", SHAFT_PROPS_RON, SHAFT_PROPS),
    ] {
        let rows: Vec<PropRow> = ron::from_str(table).map_err(|e| e.to_string())?;
        let meshes = pbd_app::models::read_glb(glb)?;
        for row in rows {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("{name}: no mesh {}", row.model))?;
            all.push((mesh, row));
        }
    }
    Ok(all)
}

/// The part a block is drawn as, and the part that turns on it.
fn parts_of(material: Material) -> Option<(&'static str, Option<&'static str>)> {
    Some(match material {
        Material::Windmill => ("windmill", Some("windmill_sails")),
        Material::WaterMill => ("water_mill", Some("water_mill_wheel")),
        Material::PowerPole => ("power_pole", None),
        Material::ElectricLamp => ("electric_lamp", None),
        Material::ElectricStove => ("electric_stove", None),
        Material::Boiler => ("boiler", None),
        Material::WaterWheel => ("water_wheel", Some("water_mill_wheel")),
        _ => return None,
    })
}

/// A fitting's part and its moving part (`early-power`, "Fittings").
fn fitting_parts(fitting: power::Fitting) -> (&'static str, &'static str) {
    match fitting {
        power::Fitting::Motor => ("motor", "motor_pulley"),
        power::Fitting::Bellows => ("bellows", "bellows_lid"),
    }
}

/// Where a fitting stands on its station, in the station's frame: by its
/// side, clear of the block; the pulley's shaft and the lid's hinge.
const FITTED_AT: Vec3 = Vec3::new(0.95, 0.0, 0.0);
const PULLEY: Vec3 = Vec3::new(0.34, 0.22, 0.0);
const LID: Vec3 = Vec3::new(-0.05, 0.5, 0.0);

/// The meshes and materials, by part, made once.
/// A part's meshes, each with its material.
type Part = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

#[derive(Resource, Default)]
pub struct PowerLooks {
    parts: BTreeMap<String, Part>,
    wire: Handle<StandardMaterial>,
}

/// Load the bake once.
pub fn load_looks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
) {
    let baked = committed().unwrap_or_else(|e| panic!("power_props: {e}"));
    let mut textures: BTreeMap<String, Handle<StandardMaterial>> = BTreeMap::new();
    let mut material_of = |name: &str| {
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
    let mut parts: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for (mesh, row) in baked {
        let handle = meshes.add(mesh.to_mesh());
        let material = material_of(&row.texture);
        parts.entry(row.part).or_default().push((handle, material));
    }
    let wire = material_of("copperwire");
    commands.insert_resource(PowerLooks { parts, wire });
}

/// A power block drawn.
#[derive(Component)]
pub struct PowerView {
    pub id: u64,
    pub leaving: bool,
    /// What it was drawn for: a gearbox's joined sides, a shaft's axis and
    /// saddle, a windmill's facing being set. Drawn again when it changes.
    pub mark: u32,
}

/// A windmill a player has faced (design 15.1): its cap turns to its
/// facing, a twelfth in `turn_s`.
#[derive(Component)]
pub struct Faced {
    pub id: u64,
    pub cell: u32,
}

/// A part that turns with its shaft network (design 15.5, "What turns"):
/// the piece whose network turns it, and how.
#[derive(Component)]
pub struct Spin {
    pub piece: u64,
    pub kind: SpinKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpinKind {
    /// A gearbox's crown wheel, about its upright axle.
    Crown,
    /// A pinion on the side at this turn about the gearbox's up, about its
    /// own stub axle.
    Pinion(f32),
    /// A level shaft, about its length.
    Shaft,
    /// An upright shaft, about its length: it turns with the crown.
    Upright,
}

/// How far each shaft network's crown wheels have turned, by network id:
/// every gear and shaft on one network turns from the one angle, so they
/// stay meshed.
#[derive(Resource, Default)]
pub struct ShaftAngles(pub BTreeMap<u64, f32>);

/// The turn about `up` that takes a model's +x to the level direction
/// `toward`, in the frame `base` stands in.
fn turn_to(base: Quat, toward: Vec3) -> f32 {
    let local = base.inverse() * toward;
    (-local.z).atan2(local.x)
}

/// The turning part of a mill: its node, about which axis, and whether it
/// is the wheel.
#[derive(Component)]
pub struct Turning {
    pub id: u64,
    pub wheel: bool,
    pub angle: f32,
    /// A fitting's moving part: the motor's pulley turns, the bellows' lid
    /// rocks.
    pub fit: Option<power::Fitting>,
}

/// A span of wire between two nodes.
#[derive(Component)]
pub struct Wire {
    pub a: u64,
    pub b: u64,
    pub leaving: bool,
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

/// Where a node's wire is held: a pole's top, a lamp's head, the roof of a
/// mill.
fn wire_m(material: Option<Material>) -> f32 {
    match material {
        Some(Material::PowerPole) => POLE_TOP_M,
        Some(Material::ElectricLamp) => 2.1,
        Some(Material::WaterMill) => 2.6,
        Some(Material::Boiler) => 1.6,
        _ => 0.9,
    }
}

/// The rotation a block stands at: up along the cell's, turned to face
/// `toward` (a mill's wheel to its water) or by its cell's hash.
fn standing(up: Vec3, toward: Option<Vec3>, cell: u32) -> Quat {
    let base = Quat::from_rotation_arc(Vec3::Y, up);
    let turn = match toward {
        Some(t) => {
            let local = base.inverse() * t;
            // The model's +x (the wheel's side) toward the water.
            (-local.z).atan2(local.x)
        }
        None => (cell % 6) as f32 * std::f32::consts::FRAC_PI_3,
    };
    base * Quat::from_rotation_y(turn)
}

/// A wire from `a` to `b` (both in the span's frame), sagging a little at
/// its middle, as a thin four-sided tube.
fn wire_mesh(a: Vec3, b: Vec3, up: Vec3) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let steps = 12;
    let radius = 0.018;
    let along = (b - a).normalize_or(Vec3::X);
    let side = along.cross(up).normalize_or(Vec3::Z);
    let over = side.cross(along).normalize_or(up);
    let sag = 0.012 * a.distance(b) + 0.05;
    let (mut positions, mut normals, mut uvs, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let mid = a.lerp(b, t) - up * (4.0 * sag * t * (1.0 - t));
        for k in 0..4 {
            let ang = k as f32 * std::f32::consts::FRAC_PI_2;
            let n = side * ang.cos() + over * ang.sin();
            positions.push((mid + n * radius).to_array());
            normals.push(n.to_array());
            uvs.push([k as f32 * 0.25, t * a.distance(b) / 0.25]);
        }
    }
    for i in 0..steps {
        for k in 0..4u32 {
            let r0 = i as u32 * 4;
            let r1 = r0 + 4;
            let (k0, k1) = (k, (k + 1) % 4);
            indices.extend([r0 + k0, r1 + k0, r1 + k1, r0 + k0, r1 + k1, r0 + k1]);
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

/// Keep the drawn power blocks and wire in step with the nodes near the
/// eye; fade what comes and goes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<PowerLooks>>,
    now: Res<PowerNow>,
    fine: Option<Res<PlanetFine>>,
    save: Res<WorldSave>,
    contact: Option<Res<pbd_app::planet::PlanetContact>>,
    (cameras, frame, time): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
        Res<Time>,
    ),
    mut views: Query<(Entity, &mut PowerView, &mut Faded), Without<Wire>>,
    mut wires: Query<(Entity, &mut Wire, &mut Faded), Without<PowerView>>,
    mut meshes: ResMut<Assets<Mesh>>,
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
    for (entity, wire, mut faded) in &mut wires {
        let goal = if wire.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if wire.leaving && faded.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    *since += dt;
    if *since < 0.25 {
        return;
    }
    *since = 0.0;
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    let drawn = |p: Vec3| pbd_app::render_origin::drawn_of(frame.as_deref(), p);
    // The blocks that should stand: near the eye, in the fine set, still
    // the block an edit placed.
    let mut wanted: BTreeMap<u64, (Node, Material, Vec3, Vec3)> = BTreeMap::new();
    for node in &now.nodes {
        let layer = (node.id & 0xffff) as u16;
        let Some(material) = material_at(&save, node.cell, layer) else {
            continue;
        };
        let Some((up, at)) = foot(&fine, node.cell, layer) else {
            continue;
        };
        if at.distance(eye) > SHOWN_M {
            continue;
        }
        wanted.insert(node.id, (*node, material, up, at));
    }
    // The shafts, gearboxes and trestles (design 15.3): each a block, drawn
    // as its baked model. What each is drawn for is its mark.
    let mut shafts: BTreeMap<u64, (u32, u16, Material, Vec3, Vec3)> = BTreeMap::new();
    let links = now
        .pieces
        .iter()
        .filter(|p| p.kind.is_link())
        .map(|p| (p.cell, p.layer));
    for (cell, layer) in links.chain(now.trestles.iter().copied()) {
        let Some(material) = material_at(&save, cell, layer) else {
            continue;
        };
        let Some((up, at)) = foot(&fine, cell, layer) else {
            continue;
        };
        if at.distance(eye) <= SHOWN_M {
            let id = pbd_core::station::record_id(cell, layer);
            shafts.insert(id, (cell, layer, material, up, at));
        }
    }
    let mark_for = |id: u64| -> u32 {
        if let Some(&(cell, layer, material, _, _)) = shafts.get(&id) {
            let sides = now
                .shaft
                .sides
                .get(&id)
                .map_or(0u32, |s| s.iter().fold(0, |m, k| m | 1 << k));
            let rests = u32::from(
                layer > 0 && pbd_app::power::holds_up(&save, Some(&fine), cell, layer - 1),
            );
            let over = material_at(&save, cell, layer + 1)
                .map_or(0, |m| u32::from(pbd_core::terrain::material_code(m)));
            return sides
                | rests << 8
                | over << 9
                | u32::from(pbd_core::terrain::material_code(material)) << 17;
        }
        // A windmill is drawn again when it is first faced.
        u32::from(power::mill_record(&save.records, id).facing.is_some())
    };
    let marks: BTreeMap<u64, u32> = wanted
        .keys()
        .chain(shafts.keys())
        .map(|id| (*id, mark_for(*id)))
        .collect();
    let mark_of = |id: u64| marks.get(&id).copied().unwrap_or(0);
    for (_, mut view, _) in &mut views {
        if view.leaving {
            continue;
        }
        let stands = wanted.contains_key(&view.id) || shafts.contains_key(&view.id);
        if stands && view.mark == mark_of(view.id) {
            wanted.remove(&view.id);
            shafts.remove(&view.id);
        } else {
            view.leaving = true;
        }
    }
    for (id, (cell, layer, material, up, at)) in &shafts {
        spawn_shaft_piece(
            &mut commands,
            &looks,
            &now,
            &save,
            &fine,
            (*id, *cell, *layer, *material),
            (*up, drawn(*at)),
            mark_of(*id),
        );
    }
    for (id, (node, material, up, at)) in &wanted {
        let fitting = power::fitted_on(&save.records, *id, *material);
        let Some((part, turning, offset)) = parts_of(*material)
            .map(|(p, t)| (p, t, Vec3::ZERO))
            .or_else(|| {
                fitting.map(|f| {
                    let (p, t) = fitting_parts(f);
                    (p, Some(t), FITTED_AT)
                })
            })
        else {
            continue;
        };
        let layer = (node.id & 0xffff) as u16;
        // A water mill turns its wheel to the water beside it.
        let toward = (*material == Material::WaterMill)
            .then(|| {
                let contact = contact.as_deref()?;
                pbd_core::roads::neighbours(node.cell)
                    .into_iter()
                    .filter(|c| pbd_app::power::flow_at(contact, *c, layer).is_some())
                    .filter_map(|c| foot(&fine, c, layer).map(|(_, p)| p - *at))
                    .next()
            })
            .flatten();
        // A faced windmill stands to its facing (design 15.1): its front,
        // the sails, toward it.
        let facing = (*material == Material::Windmill)
            .then(|| power::mill_record(&save.records, *id).facing)
            .flatten();
        let rotation = match facing {
            Some(f) => faced_rotation(*up, node.cell, f),
            None => standing(*up, toward, node.cell),
        };
        let mut root = commands.spawn((
            Transform::from_translation(drawn(*at)).with_rotation(rotation),
            Visibility::default(),
            LitByField,
            LitLikeTerrain,
            Faded(1.0),
            PowerView {
                id: *id,
                leaving: false,
                mark: mark_of(*id),
            },
        ));
        if facing.is_some() {
            root.insert(Faced {
                id: *id,
                cell: node.cell,
            });
        }
        root.with_children(|block| {
            for (mesh, material) in looks.parts.get(part).into_iter().flatten() {
                block.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(offset),
                ));
            }
            if let Some(turn) = turning {
                let wheel = turn == "water_mill_wheel";
                let pivot = match (fitting, wheel) {
                    (Some(power::Fitting::Motor), _) => offset + PULLEY,
                    (Some(power::Fitting::Bellows), _) => offset + LID,
                    (None, true) => AXLE,
                    (None, false) => HUB,
                };
                block
                    .spawn((
                        Transform::from_translation(pivot),
                        Visibility::default(),
                        Turning {
                            id: *id,
                            wheel,
                            angle: 0.0,
                            fit: fitting.filter(|_| parts_of(*material).is_none()),
                        },
                    ))
                    .with_children(|pivot| {
                        // The water wheel's own axle runs through its
                        // frame to the landward side, where a shaft meets it.
                        let axle =
                            (*material == Material::WaterWheel).then_some("water_wheel_axle");
                        for part in [Some(turn), axle].into_iter().flatten() {
                            for (mesh, material) in looks.parts.get(part).into_iter().flatten() {
                                pivot.spawn((
                                    Mesh3d(mesh.clone()),
                                    MeshMaterial3d(material.clone()),
                                ));
                            }
                        }
                    });
            }
        });
    }
    // The wire: between every two poles of one network in reach, and from
    // a pole to each mill and appliance it holds.
    let s = settings();
    let near: Vec<&Node> = now
        .nodes
        .iter()
        .filter(|n| n.kind != NodeKind::Windmill)
        .filter(|n| {
            foot(&fine, n.cell, (n.id & 0xffff) as u16)
                .is_some_and(|(_, at)| at.distance(eye) <= SHOWN_M)
        })
        .collect();
    let mut spans: BTreeSet<(u64, u64)> = BTreeSet::new();
    for pole in near.iter().filter(|n| n.kind == NodeKind::Pole) {
        let reach = power::within(
            pole.cell,
            s.line.pole_reach_cells,
            &pbd_core::roads::neighbours,
        );
        for other in &near {
            if other.id == pole.id
                || now.networks.network(other.id) != now.networks.network(pole.id)
            {
                continue;
            }
            let Some(&d) = reach.get(&other.cell) else {
                continue;
            };
            let limit = if other.kind == NodeKind::Pole {
                s.line.pole_reach_cells
            } else {
                s.line.join_reach_cells
            };
            if d <= limit {
                spans.insert((pole.id.min(other.id), pole.id.max(other.id)));
            }
        }
    }
    for (_, mut wire, _) in &mut wires {
        if !wire.leaving && !spans.remove(&(wire.a, wire.b)) {
            wire.leaving = true;
        }
    }
    let end = |id: u64| -> Option<(Vec3, Vec3)> {
        let (cell, layer) = ((id >> 16) as u32, (id & 0xffff) as u16);
        let (up, at) = foot(&fine, cell, layer)?;
        Some((up, at + up * wire_m(material_at(&save, cell, layer))))
    };
    for (a, b) in spans {
        let (Some((up, pa)), Some((_, pb))) = (end(a), end(b)) else {
            continue;
        };
        let mesh = meshes.add(wire_mesh(Vec3::ZERO, pb - pa, up));
        commands.spawn((
            Transform::from_translation(drawn(pa)),
            Visibility::default(),
            LitByField,
            LitLikeTerrain,
            Faded(1.0),
            Wire {
                a,
                b,
                leaving: false,
            },
            Mesh3d(mesh),
            MeshMaterial3d(looks.wire.clone()),
        ));
    }
}

/// The rotation a faced windmill stands at: up along its cell's, its front
/// (the model's +z, where the sails are) toward its facing.
fn faced_rotation(up: Vec3, cell: u32, facing: u8) -> Quat {
    let base = Quat::from_rotation_arc(Vec3::Y, up);
    let local = base.inverse() * pbd_app::power::facing_direction(cell, facing);
    base * Quat::from_rotation_y(local.x.atan2(local.z))
}

/// Spawn one shaft, upright shaft, gearbox or trestle (design 15.3): its
/// baked parts under one root lit as the terrain is, the turning ones
/// under pivots a transform turns.
#[allow(clippy::too_many_arguments)]
fn spawn_shaft_piece(
    commands: &mut Commands,
    looks: &PowerLooks,
    now: &PowerNow,
    save: &WorldSave,
    fine: &PlanetFine,
    (id, cell, layer, material): (u64, u32, u16, Material),
    (up, at): (Vec3, Vec3),
    mark: u32,
) {
    let base = Quat::from_rotation_arc(Vec3::Y, up);
    let ring = pbd_core::roads::ring(cell);
    // The level direction to the cell across side `k`, and how far it is.
    let side = |k: usize| -> Option<(Vec3, f32)> {
        let (_, there) = foot(fine, *ring.get(k)?, layer)?;
        let (_, here) = foot(fine, cell, layer)?;
        let to = there - here;
        let flat = to - up * to.dot(up);
        Some((flat.try_normalize()?, flat.length()))
    };
    let rests = layer > 0 && pbd_app::power::holds_up(save, Some(fine), cell, layer - 1);
    let part = |block: &mut ChildSpawnerCommands, name: &str, transform: Transform| {
        for (mesh, material) in looks.parts.get(name).into_iter().flatten() {
            block.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                transform,
            ));
        }
    };
    let spun = |block: &mut ChildSpawnerCommands,
                name: &str,
                pivot: Transform,
                inner: Transform,
                kind: SpinKind| {
        block
            .spawn((pivot, Visibility::default(), Spin { piece: id, kind }))
            .with_children(|p| {
                for (mesh, material) in looks.parts.get(name).into_iter().flatten() {
                    p.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        inner,
                    ));
                }
            });
    };
    let axis = material.shaft_axis().map(usize::from);
    // A level shaft lies along its axis; a trestle under one stands across
    // it; anything else stands square to its cell's side 0.
    let over_axis = material_at(save, cell, layer + 1)
        .and_then(|m| m.shaft_axis())
        .filter(|a| *a < 3)
        .map(usize::from);
    let lie = match (material, axis) {
        (_, Some(a)) if a < 3 => side(a),
        (Material::ShaftTrestle, _) => over_axis.and_then(side),
        _ => None,
    };
    let turn = lie
        .or_else(|| side(0))
        .map_or(0.0, |(d, _)| turn_to(base, d));
    let rotation = base * Quat::from_rotation_y(turn);
    let mut root = commands.spawn((
        Transform::from_translation(at).with_rotation(rotation),
        Visibility::default(),
        LitByField,
        LitLikeTerrain,
        Faded(1.0),
        PowerView {
            id,
            leaving: false,
            mark,
        },
    ));
    root.with_children(|block| match material {
        Material::ShaftTrestle => part(block, "shaft_trestle", Transform::IDENTITY),
        Material::WoodenShaftUp => spun(
            block,
            "shaft_upright",
            Transform::IDENTITY,
            Transform::IDENTITY,
            SpinKind::Upright,
        ),
        Material::Gearbox => {
            let joined = now.shaft.sides.get(&id).cloned().unwrap_or_default();
            part(block, "gearbox", Transform::IDENTITY);
            if !joined.contains(&power::shaft::SIDE_UP) {
                part(block, "gearbox_roof", Transform::IDENTITY);
            }
            spun(
                block,
                "gearbox_crown",
                Transform::IDENTITY,
                Transform::IDENTITY,
                SpinKind::Crown,
            );
            // A pinion on each side a shaft meets, and no other (the
            // owner: "just one attached to the shaft"), its shaft in a
            // saddle on the deck.
            for k in joined.iter().filter(|k| **k < 6) {
                let Some((d, _)) = side(usize::from(*k)) else {
                    continue;
                };
                let phi = turn_to(rotation, d);
                let out = Quat::from_rotation_y(phi);
                part(
                    block,
                    "shaft_saddle",
                    Transform::from_translation(out * Vec3::X * SEAT_M).with_rotation(out),
                );
                block
                    .spawn((Transform::from_rotation(out), Visibility::default()))
                    .with_children(|arm| {
                        spun(
                            arm,
                            "gearbox_pinion",
                            Transform::from_translation(Vec3::Y * SHAFT_Y),
                            Transform::from_translation(-Vec3::Y * SHAFT_Y),
                            SpinKind::Pinion(phi),
                        );
                    });
            }
            // The drop: the upright axle up to the next gearbox in this
            // cell, a baked upright shaft for each layer between.
            let above = now
                .pieces
                .iter()
                .filter(|p| p.cell == cell && p.layer > layer)
                .min_by_key(|p| p.layer);
            if let Some(next) = above
                && next.kind == power::shaft::PieceKind::Gearbox
                && joined.contains(&power::shaft::SIDE_UP)
            {
                for k in 1..(next.layer - layer) {
                    spun(
                        block,
                        "shaft_upright",
                        Transform::from_translation(Vec3::Y * f32::from(k)),
                        Transform::IDENTITY,
                        SpinKind::Upright,
                    );
                }
            }
        }
        _ => {
            // A level shaft: as long as its cell is across along its axis.
            let a = axis.unwrap_or(0);
            let across = match (side(a), side(a + 3)) {
                (Some((_, d0)), Some((_, d1))) => (d0 + d1) / 2.0,
                _ => SHAFT_BAKED_M,
            };
            spun(
                block,
                "shaft",
                Transform::from_translation(Vec3::Y * SHAFT_Y).with_scale(Vec3::new(
                    across / SHAFT_BAKED_M,
                    1.0,
                    1.0,
                )),
                Transform::IDENTITY,
                SpinKind::Shaft,
            );
            if rests {
                part(block, "shaft_saddle", Transform::IDENTITY);
            }
        }
    });
}

/// Turn every shaft, crown and pinion with its network (design 15.5): one
/// angle a network, so its gears stay meshed; they stand when nothing
/// drives it. Cosmetic.
pub fn spin_shafts(
    now: Res<PowerNow>,
    time: Res<Time>,
    mut angles: ResMut<ShaftAngles>,
    mut spinning: Query<(&Spin, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let nets = now.shaft.ids();
    angles.0.retain(|net, _| nets.contains(net));
    for net in nets {
        let rate = CROWN_RAD_S * now.shaft_speed(net);
        let angle = angles.0.entry(net).or_insert(0.0);
        // A whole turn of the crown is three of a pinion: keep both whole.
        *angle = (*angle + rate * dt) % std::f32::consts::TAU;
    }
    for (spin, mut transform) in &mut spinning {
        let crown = now
            .shaft
            .network(spin.piece)
            .and_then(|net| angles.0.get(&net).copied())
            .unwrap_or(0.0);
        transform.rotation = match spin.kind {
            SpinKind::Crown | SpinKind::Upright => Quat::from_rotation_y(crown),
            SpinKind::Pinion(phi) => {
                Quat::from_rotation_x(GEAR_RATIO * (crown - phi) + PINION_PHASE)
            }
            SpinKind::Shaft => Quat::from_rotation_x(GEAR_RATIO * crown),
        };
    }
}

/// Turn each faced windmill's cap toward its facing (design 15.1): a
/// twelfth of a turn in `turn_s`, never a jump.
pub fn face_windmills(
    save: Res<WorldSave>,
    time: Res<Time>,
    mut faced: Query<(&Faced, &mut Transform)>,
) {
    let s = &settings().windmill;
    let rate = std::f32::consts::TAU / f32::from(s.facing_steps.max(1)) / s.turn_s.max(0.1);
    for (mill, mut transform) in &mut faced {
        let Some(facing) = power::mill_record(&save.records, mill.id).facing else {
            continue;
        };
        let up = transform.rotation * Vec3::Y;
        let goal = faced_rotation(up, mill.cell, facing);
        transform.rotation = transform
            .rotation
            .rotate_towards(goal, rate * time.delta_secs());
    }
}

/// Turn the sails and the wheel at their share (design 13.7): the sails
/// stand in a calm and are furled in a gale; the wheel stands with the
/// sluice shut or the river still. Cosmetic: the share decides whether
/// they turn.
pub fn turn(
    now: Res<PowerNow>,
    save: Res<WorldSave>,
    time: Res<Time>,
    mut turning: Query<(&mut Turning, &mut Transform)>,
) {
    let s = settings();
    let dt = time.delta_secs();
    for (mut part, mut transform) in &mut turning {
        // A fitting moves at its station's share while the station draws
        // (`early-power`, "Fittings").
        if let Some(fit) = part.fit {
            let rate = if now.drawing(part.id) {
                FIT_RAD_S * s.fraction(now.share_of(part.id))
            } else {
                0.0
            };
            part.angle = (part.angle + rate * dt) % std::f32::consts::TAU;
            transform.rotation = match fit {
                power::Fitting::Motor => Quat::from_rotation_x(part.angle),
                power::Fitting::Bellows => Quat::from_rotation_z(0.18 * part.angle.sin()),
            };
            continue;
        }
        let rate = if part.wheel {
            let open = power::sluice_open(&save.records, part.id);
            // A water wheel's and a mill on its shaft's kW are the shaft
            // network's supply; a mill on its dynamo's the line's.
            let kw = now
                .shaft_supply
                .get(&part.id)
                .filter(|kw| **kw > 0.0)
                .or_else(|| now.supply.get(&part.id))
                .copied()
                .unwrap_or(if now.share_of(part.id) > 0 {
                    s.water_mill.rated_kw
                } else {
                    0.0
                });
            if open {
                WHEEL_RAD_S * (kw / s.water_mill.rated_kw).clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else {
            SAILS_RAD_S * s.fraction(now.sails_share(part.id))
        };
        part.angle = (part.angle + rate * dt) % std::f32::consts::TAU;
        transform.rotation = if part.wheel {
            Quat::from_rotation_x(part.angle)
        } else {
            Quat::from_rotation_z(part.angle)
        };
    }
}

/// F at a water mill: shut or open its sluice (design 13.4), through the
/// host on a joined game, by the core's rule (`power::set_sluice`) either
/// way. The eye on a pole or a lamp reads its power.
#[allow(clippy::too_many_arguments)]
pub fn sluice(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    fine: Option<Res<PlanetFine>>,
    mut save: Option<ResMut<WorldSave>>,
    now: Res<PowerNow>,
    mut interact: ResMut<Interact>,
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
    let reach = 4.5;
    let aimed = now
        .nodes
        .iter()
        .filter(|n| {
            matches!(n.kind, NodeKind::Mill | NodeKind::Pole | NodeKind::Wheel) || is_lamp(save, n)
        })
        .filter_map(|n| {
            let layer = (n.id & 0xffff) as u16;
            let (up, at) = foot(&fine, n.cell, layer)?;
            let to = at + up * 1.2 - eye;
            (to.length() <= reach && to.normalize_or_zero().dot(look) > 0.85)
                .then_some((to.length(), *n))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let detail = keys.pressed(KeyCode::AltLeft);
    // A steam engine reads its steam (`steam-and-coal-power` design 5).
    let is_engine = |p: &pbd_core::power::shaft::Piece| {
        material_at(save, p.cell, p.layer) == Some(Material::SteamEngine)
    };
    // A shaft or a gearbox reads how it turns (design 15.6).
    let shaft = now
        .pieces
        .iter()
        .filter(|p| p.kind.is_link() || is_engine(p))
        .filter_map(|p| {
            let (up, at) = foot(&fine, p.cell, p.layer)?;
            let to = at + up * SHAFT_Y - eye;
            (to.length() <= reach && to.normalize_or_zero().dot(look) > 0.9)
                .then_some((to.length(), *p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((near, piece)) = shaft
        && aimed.is_none_or(|(d, _)| near < d)
    {
        let name = material_at(save, piece.cell, piece.layer).map_or_else(
            pbd_core::locale::Localized::empty,
            pbd_core::inventory::material_name,
        );
        let line = if is_engine(&piece) {
            pbd_app::power::engine_line(&now, save, piece.id, detail)
        } else {
            pbd_app::power::shaft_line(&now, piece.id, detail)
        };
        interact.offer(Offer::new(Act::Power, name).with_detail(line));
        return;
    }
    let Some((_, node)) = aimed else {
        return;
    };
    let layer = (node.id & 0xffff) as u16;
    let line = pbd_app::power::look_line(&now, save, &node, detail);
    if node.kind != NodeKind::Mill {
        let line = if node.kind == NodeKind::Wheel {
            pbd_app::power::shaft_line(&now, node.id, detail)
        } else {
            line
        };
        let name = material_at(save, node.cell, layer).map_or_else(
            pbd_core::locale::Localized::empty,
            pbd_core::inventory::material_name,
        );
        interact.offer(Offer::new(Act::Power, name).with_detail(line));
        return;
    }
    let open = power::sluice_open(&save.records, node.id);
    let act = if open {
        Act::ShutSluice
    } else {
        Act::OpenSluice
    };
    // Held with the readout key, the mill reads its clutch, and F sets it
    // to the other (design 15.4): its dynamo and the line, or a shaft.
    let clutch = power::mill_record(&save.records, node.id)
        .clutch
        .unwrap_or_default();
    let line = if detail {
        tr(match clutch {
            power::Clutch::Line => "power.clutch_line",
            power::Clutch::Shaft => "power.clutch_shaft",
        })
    } else {
        line
    };
    interact.offer(Offer::new(act, tr("block.water_mill.name")).with_detail(line));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Power)
    {
        return;
    }
    if detail {
        let next = match clutch {
            power::Clutch::Line => power::Clutch::Shaft,
            power::Clutch::Shaft => power::Clutch::Line,
        };
        if save.joined() {
            save.send_request(pbd_core::net::protocol::Request::Clutch {
                cell: node.cell,
                layer,
                shaft: next == power::Clutch::Shaft,
            });
        } else {
            match pbd_app::power::set_clutch(
                save,
                &pbd_core::records::Author::Player(0),
                (node.cell, layer),
                next,
            ) {
                Ok(()) => info!("POWER clutch at cell {} {next:?}", node.cell),
                Err(why) => info!("POWER clutch refused: {why:?}"),
            }
        }
        return;
    }
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::Sluice {
            cell: node.cell,
            layer,
            open: !open,
        });
        return;
    }
    let material = material_at(save, node.cell, layer).unwrap_or(Material::Air);
    let was = power::mill_record(&save.records, node.id);
    match power::set_sluice(material, node.cell, layer, !open, was) {
        Ok(record) => {
            if save
                .store(&pbd_core::records::Author::Player(0), vec![record])
                .is_some()
            {
                save.note_record_kinds(&[(power::MILL_KIND, power::MILL_SCHEMA)]);
                info!(
                    "POWER sluice at cell {} {}",
                    node.cell,
                    if open { "shut" } else { "open" }
                );
            }
        }
        Err(why) => info!("POWER sluice refused: {why:?}"),
    }
}

/// The fitting in the selected slot, if it holds one (`early-power`,
/// "Fittings").
pub fn held_fitting(slots: &super::slots::Hotbar) -> Option<power::Fitting> {
    match slots.0.held().map(|s| s.item) {
        Some(pbd_core::inventory::Item::Good(g)) => power::Fitting::of_good(g.code()),
        _ => None,
    }
}

/// Whether the held fitting fits the `material` station: what F offers.
pub fn fits(save: &WorldSave, slots: &super::slots::Hotbar, material: Option<Material>) -> bool {
    !save.joined()
        && material
            .zip(held_fitting(slots))
            .is_some_and(|(m, f)| power::fit_code(m, f).is_some())
}

/// F at a station with a fitting in hand: by the core's rule
/// (`power::fit`), the `power-fit` record and the slots without the
/// fitting in one saved line, or the refusal said. Whether it was fitted.
pub fn fit_station(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    (cell, layer): (u32, u16),
    material: Material,
    note: &mut super::farm::FarmNote,
    wall_s: f32,
) -> bool {
    let Some(fitting) = held_fitting(slots) else {
        return false;
    };
    let id = pbd_core::station::record_id(cell, layer);
    let busy = !pbd_app::power::queue_empty(save, id);
    match power::fit(&save.records, material, cell, layer, fitting, busy) {
        Ok(record) => {
            let mut after = slots.0.clone();
            let at = after.selected();
            if after.take(at, 1) != 1 {
                return false;
            }
            if !save.store_with_hands(record, power::FIT_SCHEMA, &after) {
                return false;
            }
            slots.0 = after;
            info!("POWER fitted {fitting:?} at cell {cell} layer {layer}");
            true
        }
        Err(why) => {
            note.say(wall_s, why.text());
            false
        }
    }
}

/// The windmill panel's facing row (design 15.1): turn left, turn right,
/// and how well it faces the wind.
#[derive(Component)]
pub struct FacingButton(pub i8);
#[derive(Component)]
pub struct FacingLabel;

/// Spawn the row in the windmill's panel (called from `craft`).
pub fn spawn_facing_row(panel: &mut ChildSpawnerCommands, kit: &pbd_app::ui_kit::UiKit) {
    for (step, words) in [(-1i8, tr("power.turn_left")), (1, tr("power.turn_right"))] {
        panel
            .spawn((
                pbd_app::ui_kit::plaque(
                    kit,
                    pbd_app::ui_kit::Set::Stone,
                    super::craft::CRAFT_PLAQUE,
                ),
                FacingButton(step),
            ))
            .with_children(|p| {
                p.spawn(pbd_app::ui_kit::plaque_label(
                    pbd_app::ui_kit::Set::Stone,
                    words,
                ));
            });
    }
    panel
        .spawn(pbd_app::ui_kit::plaque(
            kit,
            pbd_app::ui_kit::Set::Stone,
            super::craft::CRAFT_PLAQUE,
        ))
        .with_children(|p| {
            p.spawn((
                pbd_app::ui_kit::plaque_label(
                    pbd_app::ui_kit::Set::Stone,
                    pbd_core::locale::Localized::empty(),
                ),
                FacingLabel,
            ));
        });
}

/// What the facing row reads: `Facing 87%`, `Side on`, or the wind's own
/// share on a windmill never turned.
pub fn facing_words(now: &PowerNow, id: u64) -> pbd_core::locale::Localized {
    let s = settings();
    let pct = |share: u8| (s.fraction(share) * 100.0).round() as u32;
    match now.facing.get(&id) {
        Some(0) => tr("power.side_on"),
        Some(&f) => pbd_core::locale::tr_with("power.facing", &[("percent", &pct(f))]),
        None => {
            let share = now.sails_share(id);
            if share == 0 {
                tr("power.no_wind")
            } else {
                pbd_core::locale::tr_with("power.wind", &[("percent", &pct(share))])
            }
        }
    }
}

/// The facing row pressed: the windmill turned a twelfth, through the host
/// on a joined game, by the core's rule either way.
pub fn facing_buttons(
    screen: Res<Screen>,
    at: Res<super::farm::StationAt>,
    sun: Option<Res<pbd_app::sky::Sun>>,
    now: Res<PowerNow>,
    mut save: ResMut<WorldSave>,
    buttons: Query<(&Interaction, &FacingButton), Changed<Interaction>>,
    mut labels: Query<&mut pbd_app::ui_kit::KitText, With<FacingLabel>>,
) {
    if *screen != Screen::Forge {
        return;
    }
    let Some((cell, layer)) = at.0 else {
        return;
    };
    if material_at(&save, cell, layer) != Some(Material::Windmill) {
        return;
    }
    let id = pbd_core::station::record_id(cell, layer);
    let want = facing_words(&now, id);
    for mut text in &mut labels {
        if text.text != want {
            text.text = want.clone();
        }
    }
    let Some(sun) = sun else { return };
    for (interaction, button) in &buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if save.joined() {
            let s = &settings().windmill;
            let from = power::mill_record(&save.records, id).facing.unwrap_or(0);
            save.send_request(pbd_core::net::protocol::Request::Facing {
                cell,
                layer,
                facing: power::facing_stepped(s, from, button.0),
            });
            continue;
        }
        match pbd_app::power::turn_windmill(
            &mut save,
            &pbd_core::records::Author::Player(0),
            (cell, layer),
            button.0,
            None,
            sun.clock.seconds,
        ) {
            Ok(facing) => info!("POWER windmill at cell {cell} faces {facing}"),
            Err(why) => info!("POWER windmill turn refused: {why:?}"),
        }
    }
}

fn is_lamp(save: &WorldSave, n: &Node) -> bool {
    material_at(save, n.cell, (n.id & 0xffff) as u16) == Some(Material::ElectricLamp)
}

/// Early power's systems (`early-power` tasks 3.1 to 3.3).
pub fn plugin(app: &mut App) {
    app.init_resource::<PowerNow>()
        .init_resource::<ShaftAngles>()
        .add_systems(PostStartup, load_looks)
        .add_systems(
            Update,
            (
                pbd_app::power::tick.run_if(resource_exists::<WorldSave>),
                show.run_if(resource_exists::<WorldSave>),
                turn.run_if(resource_exists::<WorldSave>),
                spin_shafts,
                face_windmills.run_if(resource_exists::<WorldSave>),
                sluice.run_if(resource_exists::<PlanetFine>),
                facing_buttons.run_if(resource_exists::<WorldSave>),
            )
                .chain(),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": every
    /// part the game draws is in the committed bake, in a settlement
    /// texture that exists, with its texture coordinates, and the round
    /// bodies are shaded smooth.
    #[test]
    fn the_power_models_are_baked_textured_and_smooth() {
        let baked = committed().unwrap();
        for m in [
            Material::Windmill,
            Material::WaterMill,
            Material::PowerPole,
            Material::ElectricLamp,
            Material::ElectricStove,
            Material::Boiler,
            Material::WaterWheel,
        ] {
            let (part, turning) = parts_of(m).unwrap();
            for p in [Some(part), turning].into_iter().flatten() {
                assert!(baked.iter().any(|(_, r)| r.part == p), "{p} is baked");
            }
        }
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
        // Shaft power's parts (design 15.3, 16.2), each one the game draws.
        for part in [
            "shaft",
            "shaft_upright",
            "shaft_saddle",
            "shaft_trestle",
            "gearbox",
            "gearbox_roof",
            "gearbox_crown",
            "gearbox_pinion",
            "water_wheel",
            "water_wheel_axle",
        ] {
            assert!(baked.iter().any(|(_, r)| r.part == part), "{part} is baked");
        }
        for name in [
            "windmill_tower",
            "boiler",
            "power_pole",
            "electric_lamp",
            "windmill_cap",
            "wooden_shaft",
            "shaft_upright",
            "gearbox_crown",
            "gearbox_pinion",
            "water_wheel_axle",
        ] {
            let (mesh, _) = baked.iter().find(|(_, r)| r.model == name).unwrap();
            let round = mesh
                .normals
                .iter()
                .filter(|n| n.iter().filter(|c| c.abs() > 0.999).count() == 0)
                .count();
            assert!(round * 2 > mesh.normals.len(), "{name} is smooth-shaded");
        }
    }

    /// design 15.3: the gearbox's gears are the bake's own bevel pair. The
    /// crown has three cogs for a pinion's one, and a pinion is turned half
    /// its pitch out of step, so the game's angles keep a cog in a gap.
    #[test]
    fn a_pinion_turns_three_times_for_the_crown_and_half_a_pitch_out() {
        let baked = committed().unwrap();
        let cogs = |name: &str| {
            let (mesh, _) = baked.iter().find(|(_, r)| r.model == name).unwrap();
            // A cog is five faces of four corners.
            mesh.positions.len() / 20
        };
        let (crown, pinion) = (cogs("gearbox_crown_cogs"), cogs("gearbox_pinion_cogs"));
        assert_eq!((crown, pinion), (36, 12));
        assert_eq!(GEAR_RATIO, crown as f32 / pinion as f32);
        assert!((PINION_PHASE - std::f32::consts::PI / pinion as f32).abs() < 1e-6);
        // A pinion on the side at `phi`: when a crown cog is at its side,
        // the pinion's angle is half a pitch off a cog of its own.
        let pitch = std::f32::consts::TAU / pinion as f32;
        for phi in [0.0f32, 1.0, 2.2, -0.7] {
            for k in 0..crown {
                let crown_angle = phi + std::f32::consts::TAU * k as f32 / crown as f32;
                let spin = GEAR_RATIO * (crown_angle - phi) + PINION_PHASE;
                let off = spin.rem_euclid(pitch);
                assert!((off - pitch / 2.0).abs() < 1e-3, "{phi} {k}: {off}");
            }
        }
        // A shaft's saddle holds it at the bake's shaft height.
        let (saddle, _) = baked
            .iter()
            .find(|(_, r)| r.model == "shaft_saddle")
            .unwrap();
        let top = saddle
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::MIN, f32::max);
        assert!((top - SHAFT_Y).abs() < 1e-4, "{top}");
        let (shaft, _) = baked
            .iter()
            .find(|(_, r)| r.model == "wooden_shaft")
            .unwrap();
        let long = shaft
            .positions
            .iter()
            .map(|p| p[0])
            .fold(f32::MIN, f32::max);
        assert!((2.0 * long - SHAFT_BAKED_M).abs() < 1e-4, "{long}");
    }

    /// The wire sags below the straight line between its two ends.
    #[test]
    fn a_wire_sags_between_its_poles() {
        let mesh = wire_mesh(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), Vec3::Y);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let lowest = p.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        assert!(lowest < -0.1, "{lowest}");
        assert!(p.iter().all(|v| v[1] < 0.05));
    }
}
