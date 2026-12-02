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
    let rows: Vec<PropRow> = ron::from_str(POWER_PROPS_RON).map_err(|e| e.to_string())?;
    let meshes = pbd_app::models::read_glb(POWER_PROPS)?;
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("power_props.glb: no mesh {}", row.model))?;
            Ok((mesh, row))
        })
        .collect()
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
    for (_, mut view, _) in &mut views {
        if view.leaving {
            continue;
        }
        if wanted.remove(&view.id).is_none() {
            view.leaving = true;
        }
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
        let rotation = standing(*up, toward, node.cell);
        let mut root = commands.spawn((
            Transform::from_translation(drawn(*at)).with_rotation(rotation),
            Visibility::default(),
            LitByField,
            LitLikeTerrain,
            Faded(1.0),
            PowerView {
                id: *id,
                leaving: false,
            },
        ));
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
                        for (mesh, material) in looks.parts.get(turn).into_iter().flatten() {
                            pivot.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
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
            let kw = now
                .supply
                .get(&part.id)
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
            SAILS_RAD_S * s.fraction(now.share_of(part.id))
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
        .filter(|n| matches!(n.kind, NodeKind::Mill | NodeKind::Pole) || is_lamp(save, n))
        .filter_map(|n| {
            let layer = (n.id & 0xffff) as u16;
            let (up, at) = foot(&fine, n.cell, layer)?;
            let to = at + up * 1.2 - eye;
            (to.length() <= reach && to.normalize_or_zero().dot(look) > 0.85)
                .then_some((to.length(), *n))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, node)) = aimed else {
        return;
    };
    let layer = (node.id & 0xffff) as u16;
    let detail = keys.pressed(KeyCode::AltLeft);
    let line = pbd_app::power::look_line(&now, save, &node, detail);
    if node.kind != NodeKind::Mill {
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
    interact.offer(Offer::new(act, tr("block.water_mill.name")).with_detail(line));
    if !keys.just_pressed(KeyCode::KeyF) || !pbd_app::interact::may(Some(&interact), Reader::Power)
    {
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
    match power::set_sluice(material, node.cell, layer, !open) {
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

fn is_lamp(save: &WorldSave, n: &Node) -> bool {
    material_at(save, n.cell, (n.id & 0xffff) as u16) == Some(Material::ElectricLamp)
}

/// Early power's systems (`early-power` tasks 3.1 to 3.3).
pub fn plugin(app: &mut App) {
    app.init_resource::<PowerNow>()
        .add_systems(PostStartup, load_looks)
        .add_systems(
            Update,
            (
                pbd_app::power::tick.run_if(resource_exists::<WorldSave>),
                show.run_if(resource_exists::<WorldSave>),
                turn.run_if(resource_exists::<WorldSave>),
                sluice.run_if(resource_exists::<PlanetFine>),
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
        for name in [
            "windmill_tower",
            "boiler",
            "power_pole",
            "electric_lamp",
            "windmill_cap",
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
