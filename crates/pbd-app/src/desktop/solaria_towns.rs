//! Solaria's settlements drawn (`intro-cutscene` design 23y, Solaria's
//! settlements): what stands on the garden world's farms, where
//! `pbd_core::farms` says, only while the live planet is one
//! `solaria_towns.ron` names.
//!
//! The fields themselves are the generator's tilled tops; here they are
//! sown with the game's own crops, drawn as a sown crop is (its stage
//! sprites on the farm's clump cards). Orchards are Solaria's baked
//! `Orchard` tree, drawn as a planted tree is. The tall windmills, solar
//! arrays, aqueduct bays, garden towers, glass domes and the monorail are
//! the baked `solaria_props.glb`; the water mill is the game's baked
//! `power_props.glb` one; houses are the building planner's presets, whole,
//! cut as a player's plan is. All of it is lit as the terrain is.
//!
//! Nothing here is saved. On any switch of the live generator every farm
//! goes and the farms are found again on a thread. A farm near the eye is
//! laid and cut on a thread and fades in; one gone past its range fades out
//! and goes.

use super::farm::{clumps_mesh, cutout, stage_sprite};
use super::regrow_view::{part_mesh, tile_image};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_app::field_light::{
    BakedField, Faded, LitByField, LitLikeTerrain, RoomLights, UNBAKED, UNBAKED_BEFORE,
};
use pbd_app::planet::{
    PlanetRenderFrame, generator_version, planet_radius, surface_height, terrain_config,
    terrain_epoch,
};
use pbd_app::towns::TownRoot;
use pbd_core::building::presets::Presets;
use pbd_core::building::site::Size;
use pbd_core::building::{Cells, Shape};
use pbd_core::farming::{Crop, Stage};
use pbd_core::farms::{self, Farm, FarmsData, Item, Kind};
use pbd_core::settlement::pieces::Meshes;
use pbd_core::terrain::Material;
use pbd_core::tree_kit::{self, Species};
use std::collections::BTreeMap;
use std::sync::Arc;

const SOLARIA_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/solaria_props.glb");
const SOLARIA_PROPS_RON: &str = include_str!("../../../../assets/models/props/solaria_props.ron");
const POWER_PROPS: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");
const POWER_PROPS_RON: &str = include_str!("../../../../assets/models/props/power_props.ron");

/// How far past its range a shown farm is kept before it fades, m.
const MARGIN_M: f32 = 80.0;
const FADE_S: f32 = 0.8;
const LOOK_S: f32 = 0.25;
/// Where the tall sails turn (`tools/art/solaria_props.py`), and the water
/// mill's wheel (`tools/art/power_props.py`), in their models' frames.
const TALL_HUB: Vec3 = Vec3::new(0.0, 13.8, 1.45);
const AXLE: Vec3 = Vec3::new(1.8, 0.9, 0.0);
/// The sails' and the wheel's turn, radians a second.
const SAILS_RATE: f32 = 0.6;
const WHEEL_RATE: f32 = 0.9;
/// An orchard tree's size against the kit's, and one on the tower's top.
const TREE_SCALE: f32 = 0.85;
const TOWER_TREE_SCALE: f32 = 0.55;
const TOWER_TOP_M: f32 = 15.55;
/// A hex row's spacing on the finest cells (2.833 m across flats), m: a
/// field is sown on every second row.
const ROW_M: f32 = 2.45;

/// One baked mesh's row in a props table.
#[derive(Clone, Debug, serde::Deserialize)]
struct PropRow {
    model: String,
    texture: String,
}

/// A part of a model: a mesh, its material, where it sits in the model's
/// frame, and whether it turns.
#[derive(Clone)]
struct Part {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    at: Transform,
    turns: Option<(Vec3, f32)>,
}

/// The looks, made once when a farm is first shown.
#[derive(Resource)]
struct Looks {
    models: BTreeMap<&'static str, Vec<Part>>,
    /// The orchard tree, a variant each.
    trees: Vec<Vec<Part>>,
    /// A crop's material by (crop, ripe).
    crops: BTreeMap<(String, bool), Handle<StandardMaterial>>,
    /// The houses' town textures.
    town: BTreeMap<String, Handle<StandardMaterial>>,
}

/// The live planet's farms.
#[derive(Resource)]
pub struct SolariaTowns {
    data: Arc<FarmsData>,
    presets: Arc<Presets>,
    generator: Option<(u32, u64)>,
    farms: Vec<Farm>,
    finding: Option<(u32, u64, Task<Vec<Farm>>)>,
    cutting: Option<(usize, u64, Task<Option<Cut>>)>,
    shown: BTreeMap<usize, Entity>,
    since: f32,
}

impl Default for SolariaTowns {
    fn default() -> Self {
        let data = FarmsData::shipped();
        let presets = Presets::shipped();
        data.validate(&presets)
            .unwrap_or_else(|e| panic!("assets/config/solaria_towns.ron: {e}"));
        Self {
            data: Arc::new(data),
            presets: Arc::new(presets),
            generator: None,
            farms: Vec::new(),
            finding: None,
            cutting: None,
            shown: BTreeMap::new(),
            since: 0.0,
        }
    }
}

/// A field's sown cards: positions, normals and uvs, relative to its
/// middle, and the crop.
struct Sown {
    middle: Vec3,
    crop: String,
    ripe: bool,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// A farm cut: its pieces, its houses' meshes and its fields' cards.
struct Cut {
    items: Vec<Item>,
    houses: Vec<Meshes>,
    fields: Vec<Sown>,
}

/// A farm drawn.
#[derive(Component)]
pub struct FarmRoot {
    farm: usize,
    pub leaving: bool,
}

/// A part that turns about its own x or z, from where it was set.
#[derive(Component)]
struct Turning {
    base: Transform,
    axis: Vec3,
    rate: f32,
}

/// The crops' clump cards, as the farm draws a sown crop: their attributes.
struct Clumps {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

fn clumps() -> Clumps {
    let mesh = clumps_mesh(1.1, 0.62);
    let f3 = |a| match mesh.attribute(a) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => Vec::new(),
    };
    let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(v)) => v.clone(),
        _ => Vec::new(),
    };
    let indices = match mesh.indices() {
        Some(i) => i.iter().map(|i| i as u32).collect(),
        None => Vec::new(),
    };
    Clumps {
        positions: f3(Mesh::ATTRIBUTE_POSITION),
        normals: f3(Mesh::ATTRIBUTE_NORMAL),
        uvs,
        indices,
    }
}

/// A field's crops: on every second row of its tilled cells, one clump of
/// cards a cell, each stood on its cell's top.
fn sow(farm: &Farm, item: &Item, data: &FarmsData) -> Option<Sown> {
    let Kind::Field {
        col,
        row,
        crop,
        ripe,
    } = &item.kind
    else {
        return None;
    };
    let cfg = terrain_config();
    let farms = cfg.farms?;
    let radius = planet_radius();
    let middle_dir = item.direction.normalize();
    let middle = middle_dir * (radius + surface_height(middle_dir));
    let reach = Vec2::new(farms.plot_m.0, farms.plot_m.1).length() * 0.5 + 3.0;
    let patch = pbd_app::builds::patch_round(middle_dir, reach);
    let cards = clumps();
    let mut out = Sown {
        middle,
        crop: crop.clone(),
        ripe: *ripe,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
    };
    let _ = data;
    for cell in &patch.cells {
        let d = cell.direction.normalize();
        let Some(at) = farms.plot_at(cfg, d) else {
            continue;
        };
        if at.farm.cell != farm.cell || (at.col, at.row) != (*col, *row) {
            continue;
        }
        if ((at.local.y / ROW_M).floor() as i32).rem_euclid(2) != 0 {
            continue;
        }
        let natural = pbd_core::planet_gen::surface_altitude(cfg, d).floor();
        if pbd_core::planet_gen::top_material(cfg, d, natural) != Material::Tilled {
            continue;
        }
        let foot = d * (radius + surface_height(d));
        let turn = Quat::from_rotation_arc(Vec3::Y, d)
            * Quat::from_rotation_y(
                (pbd_core::scatter::hash(cell.direction.x.to_bits()) % 360) as f32,
            );
        let base = out.positions.len() as u32;
        for (p, n) in cards.positions.iter().zip(&cards.normals) {
            out.positions
                .push((foot - middle + turn * Vec3::from(*p) * 0.85).to_array());
            out.normals.push((turn * Vec3::from(*n)).to_array());
        }
        out.uvs.extend_from_slice(&cards.uvs);
        out.indices.extend(cards.indices.iter().map(|i| base + *i));
    }
    (!out.indices.is_empty()).then_some(out)
}

/// Each house of `items` charted onto the real cells and cut whole.
fn cut_houses(
    items: &[Item],
    presets: &Presets,
    kits: &pbd_core::settlement::Kits,
    repeat: &dyn Fn(&str) -> f32,
) -> Vec<Meshes> {
    let radius = planet_radius();
    let mut out = Vec::new();
    for item in items {
        let Kind::House { preset, kit } = &item.kind else {
            continue;
        };
        let Some(preset) = presets.get(preset) else {
            continue;
        };
        let patch = pbd_app::builds::patch_round(item.direction, 16.0);
        let Some(at) = patch.nearest(item.direction) else {
            continue;
        };
        let turn = (item.seed % 6) as usize;
        let ground = pbd_app::builds::ground_layer;
        let mut plan = preset.plan(Size::Small);
        plan.kit = kit.clone();
        let Ok(probe) = pbd_core::building::plan::chart_plan(&patch, &plan, at, turn, 0) else {
            continue;
        };
        let Some(base) = probe
            .iter()
            .filter_map(|(_, p)| match p.shape {
                Shape::Floor { cell, .. } => ground(cell),
                _ => None,
            })
            .max()
        else {
            continue;
        };
        let pieces = match pbd_core::building::plan::chart_plan(&patch, &plan, at, turn, base) {
            Ok(p) => p,
            Err(why) => {
                warn!("SOLARIA a house did not chart: {why}");
                continue;
            }
        };
        let kept: Vec<_> = pieces
            .iter()
            .map(|(_, p)| p)
            .filter(|p| !matches!(p.shape, Shape::Lantern { .. } | Shape::Furniture { .. }))
            .collect();
        let cells = Cells::new(&patch);
        if let Some(c) = pbd_core::building::cut::cut_on(
            &cells,
            patch.keys[at],
            &kept,
            kits,
            repeat,
            radius,
            &ground,
        ) {
            out.push(c.meshes);
        }
    }
    out
}

fn read_props(
    glb: &[u8],
    ron_text: &str,
) -> Result<BTreeMap<String, (pbd_app::models::BakeMesh, String)>, String> {
    let rows: Vec<PropRow> = ron::from_str(ron_text).map_err(|e| e.to_string())?;
    let meshes = pbd_app::models::read_glb(glb)?;
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("no mesh {}", row.model))?;
            Ok((row.model, (mesh, row.texture)))
        })
        .collect()
}

/// A town texture's material, shared by every part that wears it: the
/// glazing see-through, the rest opaque.
fn town_material(
    world: &mut World,
    cache: &mut BTreeMap<String, Handle<StandardMaterial>>,
    texture: &str,
) -> Handle<StandardMaterial> {
    if let Some(h) = cache.get(texture) {
        return h.clone();
    }
    let image = pbd_app::towns::texture(world.resource::<AssetServer>(), texture);
    let glass = texture == "glasshouse";
    let handle = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(image),
            perceptual_roughness: if glass { 0.2 } else { 0.95 },
            alpha_mode: if glass {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            cull_mode: if glass {
                None
            } else {
                Some(bevy::render::render_resource::Face::Back)
            },
            ..default()
        });
    cache.insert(texture.to_string(), handle.clone());
    handle
}

fn load_looks(world: &mut World, data: &FarmsData) -> Looks {
    let mut town = BTreeMap::new();
    let mut baked = read_props(SOLARIA_PROPS, SOLARIA_PROPS_RON)
        .unwrap_or_else(|e| panic!("solaria_props: {e}"));
    baked.extend(
        read_props(POWER_PROPS, POWER_PROPS_RON).unwrap_or_else(|e| panic!("power_props: {e}")),
    );
    let mut part = |world: &mut World, name: &str, at: Transform, turns: Option<(Vec3, f32)>| {
        let (mesh, texture) = baked.get(name)?.clone();
        let material = town_material(world, &mut town, &texture);
        Some(Part {
            mesh: world.resource_mut::<Assets<Mesh>>().add(mesh.to_mesh()),
            material,
            at,
            turns,
        })
    };
    let still = Transform::IDENTITY;
    let sails = Transform::from_translation(TALL_HUB);
    let wheel = Transform::from_translation(AXLE);
    let mut models: BTreeMap<&'static str, Vec<Part>> = BTreeMap::new();
    let spin_z = Some((Vec3::Z, SAILS_RATE));
    let spin_x = Some((Vec3::X, WHEEL_RATE));
    for (model, parts) in [
        (
            "windmill",
            vec![
                ("tall_windmill_foot", still, None),
                ("tall_windmill_tower", still, None),
                ("tall_windmill_gallery", still, None),
                ("tall_windmill_cap", still, None),
                ("tall_windmill_sails", sails, spin_z),
                ("tall_windmill_hub", sails, spin_z),
            ],
        ),
        (
            "solar",
            vec![
                ("solar_array_panel", still, None),
                ("solar_array_frame", still, None),
            ],
        ),
        (
            "aqueduct",
            vec![
                ("aqueduct_bay", still, None),
                ("aqueduct_water", still, None),
            ],
        ),
        (
            "tower",
            vec![
                ("garden_tower_white", still, None),
                ("garden_tower_timber", still, None),
                ("garden_tower_hedge", still, None),
            ],
        ),
        (
            "dome",
            vec![
                ("glass_dome_plinth", still, None),
                ("glass_dome_glass", still, None),
            ],
        ),
        (
            "pylon",
            vec![
                ("monorail_pylon", still, None),
                ("monorail_saddle", still, None),
            ],
        ),
        ("beam", vec![("monorail_beam", still, None)]),
        (
            "water_mill",
            vec![
                ("water_mill_house", still, None),
                ("water_mill_frame", still, None),
                ("water_mill_roof", still, None),
                ("water_mill_wheel", wheel, spin_x),
                ("water_mill_axle", wheel, spin_x),
            ],
        ),
    ] {
        let made: Vec<Part> = parts
            .into_iter()
            .filter_map(|(name, at, turns)| part(world, name, at, turns))
            .collect();
        models.insert(model, made);
    }
    // The orchard tree: Solaria's baked species, drawn as a planted tree is.
    let tex = pbd_app::planet::tree_textures();
    let look = tree_kit::look(Species::Orchard);
    let bark = {
        let image = world
            .resource_mut::<Assets<Image>>()
            .add(tile_image(&tex, look.bark, None, false));
        world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color_texture: Some(image),
                perceptual_roughness: 0.95,
                reflectance: 0.1,
                ..default()
            })
    };
    let leaf = look.leaf.map(|leaf| {
        let image = world.resource_mut::<Assets<Image>>().add(tile_image(
            &tex,
            leaf,
            Some(look.mask),
            look.olive,
        ));
        world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(cutout(image))
    });
    let trees = (0..tree_kit::VARIANTS)
        .map(|v| {
            let model = tree_kit::build(Species::Orchard, v);
            let leaves_end = model.vertices.len() - model.vines;
            let mut parts = vec![Part {
                mesh: world
                    .resource_mut::<Assets<Mesh>>()
                    .add(part_mesh(&model.vertices[..model.bark])),
                material: bark.clone(),
                at: still,
                turns: None,
            }];
            if let Some(leaf) = &leaf
                && leaves_end > model.bark
            {
                parts.push(Part {
                    mesh: world
                        .resource_mut::<Assets<Mesh>>()
                        .add(part_mesh(&model.vertices[model.bark..leaves_end])),
                    material: leaf.clone(),
                    at: still,
                    turns: None,
                });
            }
            parts
        })
        .collect();
    // The crops' stage sprites, as the farm draws them.
    let mut crops = BTreeMap::new();
    for code in &data.crops {
        let Some(crop) = Crop::by_code(code) else {
            continue;
        };
        for ripe in [true, false] {
            let stage = if ripe { Stage::Ripe } else { Stage::Growing };
            let image = world
                .resource::<AssetServer>()
                .load(stage_sprite(crop, stage));
            let m = world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(cutout(image));
            crops.insert((code.clone(), ripe), m);
        }
    }
    Looks {
        models,
        trees,
        crops,
        town,
    }
}

/// Where the viewer is in the planet's frame: the active camera.
fn viewer(world: &mut World) -> Option<Vec3> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>();
    cameras
        .iter(world)
        .find(|(c, _)| c.is_active)
        .map(|(_, at)| (at.translation().as_dvec3() - centre).as_vec3())
}

/// A piece's turn on the planet at `up`: its model's +x toward its yaw
/// (from east toward north), +y up.
fn turn_at(up: Vec3, yaw: f32) -> Quat {
    let (north, east) = pbd_core::geo::north_east(up);
    let x = (east * yaw.cos() + north * yaw.sin()).normalize();
    let z = x.cross(up).normalize();
    Quat::from_mat3(&Mat3::from_cols(x, up, z))
}

fn spawn_parts(world: &mut World, holder: Entity, parts: &[Part]) {
    for part in parts {
        let mut child = world.spawn((
            Mesh3d(part.mesh.clone()),
            MeshMaterial3d(part.material.clone()),
            part.at,
        ));
        if let Some((axis, rate)) = part.turns {
            child.insert(Turning {
                base: part.at,
                axis,
                rate,
            });
        }
        let child = child.id();
        world.entity_mut(holder).add_child(child);
    }
}

fn holder(world: &mut World, root: Entity, transform: Transform) -> Entity {
    let h = world.spawn((transform, Visibility::default())).id();
    world.entity_mut(root).add_child(h);
    h
}

/// Spawn a farm's cut under one root, faded out, to fade in.
fn spawn_farm(world: &mut World, farm: usize, cut: Cut) -> Entity {
    let centre = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let root = world
        .spawn((
            Name::new("Farm"),
            FarmRoot {
                farm,
                leaving: false,
            },
            TownRoot,
            LitByField,
            LitLikeTerrain,
            Faded(1.0),
            Transform::from_translation(centre),
            Visibility::default(),
        ))
        .id();
    let mut looks = world.remove_resource::<Looks>().expect("looks loaded");
    let radius = planet_radius();
    // The houses: the planner's pieces, as a player's building is drawn.
    for meshes in &cut.houses {
        for (name, buf) in meshes {
            let n = buf.positions.len();
            let mesh = pbd_app::towns::to_mesh(buf)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![UNBAKED; n])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![UNBAKED_BEFORE; n]);
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
            let material = town_material(world, &mut looks.town, name);
            let child = world
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::default(),
                    BakedField::default(),
                    RoomLights(Vec::new()),
                ))
                .id();
            world.entity_mut(root).add_child(child);
        }
    }
    // The fields' crops.
    for sown in cut.fields {
        let Some(material) = looks.crops.get(&(sown.crop.clone(), sown.ripe)).cloned() else {
            continue;
        };
        let mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, sown.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, sown.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sown.uvs)
        .with_inserted_indices(bevy::mesh::Indices::U32(sown.indices));
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let child = world
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(sown.middle),
            ))
            .id();
        world.entity_mut(root).add_child(child);
    }
    // The pieces, each standing on its ground.
    let ground_at = |d: Vec3| radius + surface_height(d);
    for item in &cut.items {
        let up = item.direction.normalize();
        let rotation = turn_at(up, item.yaw);
        let foot = up * ground_at(up);
        match &item.kind {
            Kind::House { .. } | Kind::Field { .. } => {}
            Kind::Tree => {
                let set = &looks.trees[(item.seed as usize) % looks.trees.len()];
                let h = holder(
                    world,
                    root,
                    Transform::from_translation(foot - up * 0.1)
                        .with_rotation(rotation)
                        .with_scale(Vec3::splat(TREE_SCALE)),
                );
                spawn_parts(world, h, &set.clone());
            }
            Kind::Tower => {
                let h = holder(
                    world,
                    root,
                    Transform::from_translation(foot - up * 0.2).with_rotation(rotation),
                );
                spawn_parts(world, h, &looks.models["tower"].clone());
                let set = looks.trees[0].clone();
                let t = holder(
                    world,
                    h,
                    Transform::from_translation(Vec3::Y * TOWER_TOP_M)
                        .with_scale(Vec3::splat(TOWER_TREE_SCALE)),
                );
                spawn_parts(world, t, &set);
            }
            Kind::Aqueduct { deck_m } => {
                let h = holder(
                    world,
                    root,
                    Transform::from_translation(up * (radius + deck_m)).with_rotation(rotation),
                );
                spawn_parts(world, h, &looks.models["aqueduct"].clone());
            }
            Kind::Pylon { next } => {
                let h = holder(
                    world,
                    root,
                    Transform::from_translation(foot - up * 0.3).with_rotation(rotation),
                );
                spawn_parts(world, h, &looks.models["pylon"].clone());
                // The beam from this saddle to the next.
                let there = cut.items[*next].direction.normalize();
                let a = foot - up * 0.3;
                let b = there * ground_at(there) - there * 0.3;
                let (a_top, b_top) = (a + up * 7.0, b + there * 7.0);
                let along = b_top - a_top;
                let length = along.length();
                if length > 0.1 {
                    let dir = along / length;
                    let y = (up - dir * up.dot(dir)).normalize_or(up);
                    let x = y.cross(dir);
                    let turn = Quat::from_mat3(&Mat3::from_cols(x, y, dir));
                    let beam = holder(
                        world,
                        root,
                        Transform::from_translation(a_top - turn * Vec3::Y * 7.0)
                            .with_rotation(turn)
                            .with_scale(Vec3::new(1.0, 1.0, length)),
                    );
                    spawn_parts(world, beam, &looks.models["beam"].clone());
                }
            }
            other => {
                let (model, sink) = match other {
                    Kind::Windmill => ("windmill", 0.3),
                    Kind::WaterMill => ("water_mill", 0.2),
                    Kind::Solar => ("solar", 0.1),
                    Kind::Dome => ("dome", 0.15),
                    _ => continue,
                };
                let h = holder(
                    world,
                    root,
                    Transform::from_translation(foot - up * sink).with_rotation(rotation),
                );
                spawn_parts(world, h, &looks.models[model].clone());
            }
        }
    }
    world.insert_resource(looks);
    root
}

/// Keep the live planet's farms: worked out again on a switch of world,
/// cut and shown near the eye, faded in and out; their sails and wheels
/// turning.
pub fn sync(world: &mut World) {
    if !world.contains_resource::<SolariaTowns>() {
        world.init_resource::<SolariaTowns>();
    }
    let dt = world.resource::<Time>().delta_secs();
    let generator = generator_version();
    let epoch = terrain_epoch();
    // The sails and the wheels.
    let t = world.resource::<Time>().elapsed_secs();
    let mut turning = world.query::<(&Turning, &mut Transform)>();
    for (turn, mut at) in turning.iter_mut(world) {
        *at = turn.base * Transform::from_rotation(Quat::from_axis_angle(turn.axis, t * turn.rate));
    }
    let stale = world.resource::<SolariaTowns>().generator != Some((generator, epoch));
    if stale
        && world
            .resource::<SolariaTowns>()
            .finding
            .as_ref()
            .is_none_or(|(g, e, _)| (*g, *e) != (generator, epoch))
    {
        let shown: Vec<Entity> = std::mem::take(&mut world.resource_mut::<SolariaTowns>().shown)
            .into_values()
            .collect();
        for e in shown {
            if let Ok(e) = world.get_entity_mut(e) {
                e.despawn();
            }
        }
        let mut leaving = world.query_filtered::<Entity, With<FarmRoot>>();
        let all: Vec<Entity> = leaving.iter(world).collect();
        for e in all {
            world.entity_mut(e).despawn();
        }
        let mut towns = world.resource_mut::<SolariaTowns>();
        towns.farms.clear();
        towns.cutting = None;
        towns.generator = None;
        let data = towns.data.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let cfg = terrain_config();
            let Some(farms) = cfg.farms.filter(|_| data.on(generator)) else {
                return Vec::new();
            };
            let started = std::time::Instant::now();
            let found = farms.all(cfg);
            info!(
                "SOLARIA {} farms on generator {generator} in {:.0} ms",
                found.len(),
                started.elapsed().as_secs_f64() * 1e3
            );
            found
        });
        towns.finding = Some((generator, epoch, task));
    }
    let found = {
        let mut towns = world.resource_mut::<SolariaTowns>();
        match towns.finding.as_mut() {
            Some((g, e, task)) => block_on(future::poll_once(task)).map(|s| (*g, *e, s)),
            None => None,
        }
    };
    if let Some((g, e, farms)) = found {
        let mut towns = world.resource_mut::<SolariaTowns>();
        towns.finding = None;
        if (g, e) == (generator, epoch) {
            towns.farms = farms;
            towns.generator = Some((g, e));
        }
    }
    // Fades.
    let step = dt / FADE_S;
    let mut roots = world.query::<(Entity, &FarmRoot, &mut Faded)>();
    let mut gone = Vec::new();
    for (entity, root, mut faded) in roots.iter_mut(world) {
        let goal = if root.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if root.leaving && faded.0 >= 1.0 {
            gone.push((entity, root.farm));
        }
    }
    for (e, farm) in gone {
        debug!("SOLARIA farm {farm} goes");
        world.entity_mut(e).despawn();
    }
    if world.resource::<SolariaTowns>().generator != Some((generator, epoch)) {
        return;
    }
    let done = {
        let mut towns = world.resource_mut::<SolariaTowns>();
        match towns.cutting.as_mut() {
            Some((farm, e, task)) => block_on(future::poll_once(task)).map(|c| (*farm, *e, c)),
            None => None,
        }
    };
    if let Some((farm, e, cut)) = done {
        world.resource_mut::<SolariaTowns>().cutting = None;
        if let Some(cut) = cut.filter(|_| e == epoch) {
            if !world.contains_resource::<Looks>() {
                let data = world.resource::<SolariaTowns>().data.clone();
                let looks = load_looks(world, &data);
                world.insert_resource(looks);
            }
            let at = pbd_core::geo::lat_lon(world.resource::<SolariaTowns>().farms[farm].centre);
            let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
            for item in &cut.items {
                let name = match item.kind {
                    Kind::House { .. } => "house",
                    Kind::Windmill => "windmill",
                    Kind::WaterMill => "water_mill",
                    Kind::Solar => "solar",
                    Kind::Tree => "tree",
                    Kind::Tower => "tower",
                    Kind::Dome => "dome",
                    Kind::Pylon { .. } => "pylon",
                    Kind::Aqueduct { .. } => "aqueduct_bay",
                    Kind::Field { .. } => "field",
                };
                *kinds.entry(name).or_default() += 1;
                if matches!(item.kind, Kind::Tower | Kind::Dome | Kind::WaterMill)
                    || (matches!(item.kind, Kind::Tree) && kinds["tree"] == 1)
                    || (matches!(item.kind, Kind::Aqueduct { .. }) && kinds["aqueduct_bay"] == 1)
                {
                    let at = pbd_core::geo::lat_lon(item.direction);
                    debug!(
                        "SOLARIA {name} at --at {:.5} {:.5}",
                        at.lat.to_degrees(),
                        at.lon.to_degrees()
                    );
                }
            }
            info!(
                "SOLARIA farm {farm} at --at {:.4} {:.4} stands: {kinds:?}, {} houses cut, {} fields sown",
                at.lat.to_degrees(),
                at.lon.to_degrees(),
                cut.houses.len(),
                cut.fields.len()
            );
            let root = spawn_farm(world, farm, cut);
            world
                .resource_mut::<SolariaTowns>()
                .shown
                .insert(farm, root);
        }
    }
    {
        let mut towns = world.resource_mut::<SolariaTowns>();
        towns.since += dt;
        if towns.since < LOOK_S {
            return;
        }
        towns.since = 0.0;
    }
    let Some(eye) = viewer(world) else {
        return;
    };
    let radius = planet_radius();
    let (near, far): (Vec<usize>, Vec<usize>) = {
        let towns = world.resource::<SolariaTowns>();
        let shown_m = towns.data.shown_m;
        let distance = |i: usize| (towns.farms[i].centre * radius - eye).length();
        let near = (0..towns.farms.len())
            .filter(|&i| distance(i) <= shown_m && !towns.shown.contains_key(&i))
            .collect();
        let far = towns
            .shown
            .keys()
            .copied()
            .filter(|&i| distance(i) > shown_m + MARGIN_M)
            .collect();
        (near, far)
    };
    for i in far {
        if let Some(e) = world.resource_mut::<SolariaTowns>().shown.remove(&i)
            && let Some(mut root) = world.get_mut::<FarmRoot>(e)
        {
            root.leaving = true;
        }
    }
    if world.resource::<SolariaTowns>().cutting.is_some() {
        return;
    }
    let Some(&farm) = near.iter().min_by(|&&a, &&b| {
        let towns = world.resource::<SolariaTowns>();
        let d = |i: usize| (towns.farms[i].centre * radius - eye).length();
        d(a).total_cmp(&d(b))
    }) else {
        return;
    };
    let kits = pbd_app::builds::kits_in(world);
    let repeat = pbd_app::towns::repeat_in(world);
    let (data, presets, f) = {
        let towns = world.resource::<SolariaTowns>();
        (towns.data.clone(), towns.presets.clone(), towns.farms[farm])
    };
    let task = AsyncComputeTaskPool::get().spawn(async move {
        if terrain_epoch() != epoch {
            return None;
        }
        let cfg = terrain_config();
        let farms_cfg = cfg.farms?;
        let items = farms::lay(&f, &farms_cfg, cfg, &data);
        let houses = cut_houses(&items, &presets, &kits, &repeat);
        let fields = items
            .iter()
            .filter_map(|item| sow(&f, item, &data))
            .collect();
        Some(Cut {
            items,
            houses,
            fields,
        })
    });
    world.resource_mut::<SolariaTowns>().cutting = Some((farm, epoch, task));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece stands up its ground's up, its model's +x toward its yaw
    /// (from east toward north), and the turn is a rotation, not a mirror.
    #[test]
    fn a_piece_stands_up_and_faces_its_yaw() {
        for up in [
            Vec3::Y,
            Vec3::new(0.3, 0.5, -0.8).normalize(),
            Vec3::new(-0.9, -0.1, 0.4).normalize(),
        ] {
            let (north, east) = pbd_core::geo::north_east(up);
            for yaw in [0.0f32, 1.0, 2.5, -2.0] {
                let turn = turn_at(up, yaw);
                assert!((turn * Vec3::Y).distance(up) < 1e-4);
                let x = east * yaw.cos() + north * yaw.sin();
                assert!((turn * Vec3::X).distance(x.normalize()) < 1e-4);
                assert!((turn.length() - 1.0).abs() < 1e-4);
                assert!(Mat3::from_quat(turn).determinant() > 0.99);
            }
        }
    }

    /// The baked models the farms place are all in the file, each in a
    /// settlement texture with its manifest row.
    #[test]
    fn the_baked_models_are_there() {
        let baked = read_props(SOLARIA_PROPS, SOLARIA_PROPS_RON).expect("solaria_props");
        let manifest = include_str!("../../../../assets/textures/settlement/manifest.ron");
        for name in [
            "tall_windmill_tower",
            "tall_windmill_sails",
            "solar_array_panel",
            "aqueduct_bay",
            "garden_tower_hedge",
            "glass_dome_glass",
            "monorail_pylon",
            "monorail_beam",
        ] {
            let (_, texture) = baked.get(name).unwrap_or_else(|| panic!("no {name}"));
            assert!(
                manifest.contains(&format!("name: \"{texture}\"")),
                "{name}'s texture {texture} has no manifest row"
            );
        }
    }
}
