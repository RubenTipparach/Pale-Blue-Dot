//! Advanced smelting's stations drawn (`advanced-smelting` task 2.1d): the
//! coke oven, the blast furnaces, the rolling mill, the glass kiln, the loom
//! and the tar kiln standing in their cells.
//!
//! The models are `assets/models/props/smelting_props.glb`
//! (`tools/art/smelting_props.py`): loaded once, never built here. Each
//! stands under a root with `LitByField` and `LitLikeTerrain`, so it is lit
//! as the ground under it is. What they make, their panels and their power
//! are the stations' and the line's own (`desktop::craft`,
//! `pbd_app::power`).

use bevy::prelude::*;
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::planet::{PlanetFine, planet_radius};
use pbd_app::power::material_at;
use pbd_app::saves::WorldSave;
use pbd_core::column;
use pbd_core::smelting::BLOCKS;
use pbd_core::terrain::Material;
use std::collections::BTreeMap;

const PROPS: &[u8] = include_bytes!("../../../../assets/models/props/smelting_props.glb");
const PROPS_RON: &str = include_str!("../../../../assets/models/props/smelting_props.ron");

/// How far from the eye the stations are drawn, m.
const SHOWN_M: f32 = 96.0;
/// How long a station fades in or out, s.
const FADE_S: f32 = 0.6;

/// One baked mesh's row in `smelting_props.ron`.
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
                .ok_or_else(|| format!("smelting_props.glb: no mesh {}", row.model))?;
            Ok((mesh, row))
        })
        .collect()
}

/// The part a station block is drawn as.
fn part_of(material: Material) -> Option<&'static str> {
    Some(match material {
        Material::CokeOven => "coke_oven",
        Material::BlastFurnace => "blast_furnace",
        Material::AdvancedBlastFurnace => "advanced_blast_furnace",
        Material::RollingMill => "rolling_mill",
        Material::GlassKiln => "glass_kiln",
        Material::Loom => "loom",
        Material::TarKiln => "tar_kiln",
        _ => return None,
    })
}

/// A part's meshes, each with its material.
type Part = Vec<(Handle<Mesh>, Handle<StandardMaterial>)>;

/// The bake loaded once.
#[derive(Resource, Default)]
pub struct SmeltingLooks {
    parts: BTreeMap<String, Part>,
}

/// Load the bake once.
pub fn load_looks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
) {
    let baked = committed().unwrap_or_else(|e| panic!("smelting_props: {e}"));
    let mut textures: BTreeMap<String, Handle<StandardMaterial>> = BTreeMap::new();
    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    for (mesh, row) in baked {
        let material = textures
            .entry(row.texture.clone())
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(pbd_app::towns::texture(&assets, &row.texture)),
                    perceptual_roughness: if row.texture == "iron" { 0.6 } else { 0.92 },
                    ..default()
                })
            })
            .clone();
        parts
            .entry(row.part)
            .or_default()
            .push((meshes.add(mesh.to_mesh()), material));
    }
    commands.insert_resource(SmeltingLooks { parts });
}

/// A station drawn: its cell and layer.
#[derive(Component)]
pub struct SmeltingView {
    pub at: (u32, u16),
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

/// The rotation a station stands at: up along its cell's, turned by its
/// cell.
fn standing(up: Vec3, cell: u32) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, up)
        * Quat::from_rotation_y((cell % 6) as f32 * std::f32::consts::FRAC_PI_3)
}

/// Keep the drawn stations in step with the blocks near the eye; fade what
/// comes and goes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<SmeltingLooks>>,
    fine: Option<Res<PlanetFine>>,
    save: Res<WorldSave>,
    (cameras, frame, time): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
        Res<Time>,
    ),
    mut views: Query<(Entity, &mut SmeltingView, &mut Faded)>,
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
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    let drawn = |p: Vec3| pbd_app::render_origin::drawn_of(frame.as_deref(), p);
    // The stations that should stand: an edit placed them, they are still
    // there, and they are near the eye.
    let mut wanted: BTreeMap<(u32, u16), (Material, Vec3, Vec3)> = BTreeMap::new();
    for edit in save.edits.all() {
        if !BLOCKS.contains(&edit.material)
            || material_at(&save, edit.cell, edit.layer) != Some(edit.material)
        {
            continue;
        }
        let Some((up, at)) = foot(&fine, edit.cell, edit.layer) else {
            continue;
        };
        if at.distance(eye) <= SHOWN_M {
            wanted.insert((edit.cell, edit.layer), (edit.material, up, at));
        }
    }
    for (_, mut view, _) in &mut views {
        if !view.leaving && wanted.remove(&view.at).is_none() {
            view.leaving = true;
        }
    }
    for ((cell, layer), (material, up, at)) in wanted {
        let Some(part) = part_of(material) else {
            continue;
        };
        commands
            .spawn((
                Transform::from_translation(drawn(at)).with_rotation(standing(up, cell)),
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                SmeltingView {
                    at: (cell, layer),
                    leaving: false,
                },
            ))
            .with_children(|station| {
                for (mesh, material) in looks.parts.get(part).into_iter().flatten() {
                    station.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
            });
    }
}

/// Advanced smelting's systems.
pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, load_looks)
        .add_systems(Update, show.run_if(resource_exists::<WorldSave>));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": every
    /// station is drawn from the committed bake, in settlement textures that
    /// exist, with texture coordinates, and its round bodies shaded smooth.
    #[test]
    fn the_smelting_models_are_baked_textured_and_smooth() {
        let baked = committed().unwrap();
        for m in BLOCKS {
            let part = part_of(m).unwrap();
            assert!(baked.iter().any(|(_, r)| r.part == part), "{part} is baked");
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
            "coke_oven",
            "blast_furnace",
            "adv_blast_furnace",
            "tar_kiln",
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
}
