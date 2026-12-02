//! The planted plants' draw (`regrow-everything` design 4): one entity per
//! `plant` record near the eye, lit as the terrain is and faded in and out
//! as the crops are, at its stage's size.
//!
//! A tree is its species' own tree-kit model (`pbd_core::tree_kit::build`,
//! variant 0), the model and the 32 px tiles the GPU tree draw uses, made
//! into a mesh once: the bark tile, and the leaf tile cut by the shader's
//! leaf mask, sampled nearest. Ferns and grass are clumps of crossed cards
//! of their baked sprites. Drawn only: nothing here decides anything.

use super::farm::{FADE_S, SHOWN_M, clumps_mesh, cutout, standing};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::planet::PlanetFine;
use pbd_app::saves::WorldSave;
use pbd_core::regrow::{Grows, PLANT_KIND, Plant, Planted};
use pbd_core::terrain::Material;
use pbd_core::tree_kit::{self, Tex, Textures};
use std::collections::HashMap;

/// Each plant's look, by plant index: its meshes and their materials.
#[derive(Resource, Default)]
pub struct RegrowLooks(
    pub Vec<Vec<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    /// A fruit tree's hanging fruit (`more-crops` design 3), by plant index.
    pub Vec<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
);

/// Fruit cards at a model's fruit anchors: two crossed quads each, `size`
/// metres, normals up as the crops' cards are.
fn fruit_mesh(anchors: &[[f32; 3]], size: f32) -> Mesh {
    let (mut positions, mut normals, mut uvs, mut indices) = (
        Vec::<[f32; 3]>::new(),
        Vec::new(),
        Vec::new(),
        Vec::<u32>::new(),
    );
    for a in anchors {
        let c = Vec3::from_array(*a);
        for q in 0..2 {
            let turn = q as f32 * std::f32::consts::FRAC_PI_2 + 0.3;
            let across = Vec3::new(turn.cos(), 0.0, turn.sin()) * (size * 0.5);
            let base = positions.len() as u32;
            for (corner, uv) in [
                (c - across - Vec3::Y * size * 0.5, [0.0, 1.0]),
                (c + across - Vec3::Y * size * 0.5, [1.0, 1.0]),
                (c + across + Vec3::Y * size * 0.5, [1.0, 0.0]),
                (c - across + Vec3::Y * size * 0.5, [0.0, 0.0]),
            ] {
                positions.push(corner.to_array());
                normals.push([0.0, 1.0, 0.0]);
                uvs.push(uv);
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

/// A drawn planted plant.
#[derive(Component)]
pub struct PlantView {
    cell: u32,
    plant: Plant,
    /// The drawn size, in hundredths, so a stage change redraws it.
    size: u16,
    leaving: bool,
}

/// A 32 x 32 tile as an image: the kit tile's texels, `cut` by the leaf
/// mask where it is one. Image rows run down from v = 0, the shader's
/// `at_uv` up from the bottom, so row `r` is the tile's row `31 - r`.
pub(super) fn tile_image(tex: &Textures, tile: Tex, cut: Option<u32>, olive: bool) -> Image {
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for r in 0..32u32 {
        for x in 0..32u32 {
            let mut c = tex.texel(tile, x, 31 - r);
            if olive {
                let lin = c.map(|v| (f32::from(v) / 255.0).powf(2.2));
                c = tree_kit::olive(lin).map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
            }
            let uv = [(x as f32 + 0.5) / 32.0, (r as f32 + 0.5) / 32.0];
            let a = cut.map_or(255, |m| if tree_kit::leaf_mask(uv, m) { 255 } else { 0 });
            rgba.extend_from_slice(&[c[0], c[1], c[2], a]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::nearest()
    });
    image
}

/// A run of the model's triangles as a mesh.
pub(super) fn part_mesh(verts: &[tree_kit::TreeVertex]) -> Mesh {
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        verts.iter().map(|v| v.position).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        verts.iter().map(|v| v.normal).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        verts.iter().map(|v| v.uv).collect::<Vec<_>>(),
    )
}

/// Build every plant's look once: the trees from the kit, the fern and the
/// grass from their sprites.
pub fn make_looks(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let tex = pbd_app::planet::tree_textures();
    let looks = Plant::all()
        .map(|plant| match plant.row().grows {
            Grows::Tree(species) => {
                let model = tree_kit::build(species, 0);
                let look = tree_kit::look(species);
                let leaves_end = model.vertices.len() - model.vines;
                let mut parts = vec![(
                    meshes.add(part_mesh(&model.vertices[..model.bark])),
                    materials.add(StandardMaterial {
                        base_color_texture: Some(
                            images.add(tile_image(&tex, look.bark, None, false)),
                        ),
                        perceptual_roughness: 0.95,
                        reflectance: 0.1,
                        ..default()
                    }),
                )];
                if let Some(leaf) = look.leaf
                    && leaves_end > model.bark
                {
                    parts.push((
                        meshes.add(part_mesh(&model.vertices[model.bark..leaves_end])),
                        materials.add(cutout(images.add(tile_image(
                            &tex,
                            leaf,
                            Some(look.mask),
                            look.olive,
                        )))),
                    ));
                }
                parts
            }
            Grows::Fern => vec![(
                meshes.add(clumps_mesh(0.7, 0.18)),
                materials.add(cutout(assets.load("items/plants/fern.png"))),
            )],
            Grows::Grass => vec![(
                meshes.add(clumps_mesh(0.45, 0.28)),
                materials.add(cutout(assets.load("items/plants/grass.png"))),
            )],
        })
        .collect();
    let fruit = Plant::all()
        .map(|plant| {
            let good = plant.row().fruit?;
            let Grows::Tree(species) = plant.row().grows else {
                return None;
            };
            let model = tree_kit::build(species, 0);
            Some((
                meshes.add(fruit_mesh(&model.anchors, 0.35)),
                materials.add(cutout(
                    assets.load(format!("items/plants/fruit-{}.png", good.code())),
                )),
            ))
        })
        .collect();
    commands.insert_resource(RegrowLooks(looks, fruit));
}

/// Keep the drawn plants in step with the records and the clock.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<RegrowLooks>>,
    fine: Res<PlanetFine>,
    save: Res<WorldSave>,
    regrow: Option<Res<pbd_app::config::RegrowConfig>>,
    gather: Option<Res<pbd_app::config::GatherConfig>>,
    sun: Res<pbd_app::sky::Sun>,
    time: Res<Time>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    mut views: Query<(Entity, &mut PlantView, &mut Faded)>,
    mut since: Local<f32>,
) {
    let Some(looks) = looks else { return };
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
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    let settings = regrow.map_or_else(Default::default, |r| r.0);
    let axe_logs = super::farm::axe_logs(gather.as_deref());
    let now_s = sun.clock.seconds;
    let mut keys: HashMap<u32, usize> = HashMap::new();
    let mut wanted: HashMap<u32, (Plant, u16, usize, u16)> = HashMap::new();
    for record in save.records.of_kind(PLANT_KIND) {
        let Some(planted) = record.read::<Planted>() else {
            continue;
        };
        let Some(plant) = planted.kind() else {
            continue;
        };
        if !planted.stands(axe_logs) {
            continue;
        }
        let cell = record.id as u32;
        if keys.is_empty() {
            keys = fine
                .set
                .finest_records()
                .iter()
                .enumerate()
                .map(|(i, r)| (r.key(), i))
                .collect();
        }
        let Some(&index) = keys.get(&cell) else {
            continue;
        };
        let Some(column) = fine.set.columns.column(index) else {
            continue;
        };
        let layer = usize::from(planted.layer);
        let ground = column.material(layer);
        if ground == Material::Air
            || ground.is_water()
            || column.material(layer + 1) != Material::Air
        {
            continue;
        }
        let Some(t) = standing(&fine, index, layer, 0.0) else {
            continue;
        };
        if t.translation.distance(eye) >= SHOWN_M {
            continue;
        }
        // The size in hundredths, and a thousand more while fruit hangs, so
        // a picking or a regrowth redraws it.
        let fruit = planted.fruit(&settings, now_s, axe_logs).is_some();
        let size =
            (planted.scale(&settings, now_s) * 100.0).round() as u16 + u16::from(fruit) * 1000;
        wanted.insert(cell, (plant, size, index, planted.layer));
    }
    for (_, mut view, _) in &mut views {
        if view.leaving {
            continue;
        }
        match wanted.get(&view.cell) {
            Some(&(plant, size, _, _)) if (plant, size) == (view.plant, view.size) => {
                wanted.remove(&view.cell);
            }
            _ => view.leaving = true,
        }
    }
    for (cell, (plant, size, index, layer)) in wanted {
        let turn = (cell % 360) as f32 * std::f32::consts::PI / 180.0;
        let Some(mut transform) = standing(&fine, index, usize::from(layer), turn) else {
            continue;
        };
        transform.translation =
            pbd_app::render_origin::drawn_of(frame.as_deref(), transform.translation);
        transform.scale = Vec3::splat(f32::from(size % 1000) / 100.0);
        commands
            .spawn((
                transform,
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                PlantView {
                    cell,
                    plant,
                    size,
                    leaving: false,
                },
            ))
            .with_children(|parent| {
                for (mesh, material) in &looks.0[plant.index()] {
                    parent.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
                if size >= 1000
                    && let Some((mesh, material)) = &looks.1[plant.index()]
                {
                    parent.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
            });
    }
}
