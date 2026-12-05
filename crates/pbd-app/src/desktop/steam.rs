//! Steam power drawn (`steam-and-coal-power` design 9, task 4.2): the steam
//! boiler and the steam engine standing in their cells, the engine's
//! flywheel turning with its shaft and smoke rising from a fired boiler.
//!
//! The models are `assets/models/props/steam_props.glb`
//! (`tools/art/steam_props.py`): loaded once, never built here. The
//! flywheel turns by its transform and the smoke puffs are baked cards this
//! moves. Each block stands under a root with `LitByField` and
//! `LitLikeTerrain`, so it is lit as the ground under it is. What a boiler
//! burns and what an engine gives are the rule's (`pbd_core::steam`,
//! `pbd_app::power`); nothing here is read by one.

use bevy::prelude::*;
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::planet::{PlanetFine, planet_radius};
use pbd_app::power::{PowerNow, material_at};
use pbd_app::saves::WorldSave;
use pbd_core::column;
use pbd_core::station::record_id;
use pbd_core::steam::BLOCKS;
use pbd_core::terrain::Material;
use std::collections::BTreeMap;

const PROPS: &[u8] = include_bytes!("../../../../assets/models/props/steam_props.glb");
const PROPS_RON: &str = include_str!("../../../../assets/models/props/steam_props.ron");

/// How far from the eye the blocks are drawn, m.
const SHOWN_M: f32 = 96.0;
/// How long a block fades in or out, s.
const FADE_S: f32 = 0.6;
/// The flywheel's turning at a full shaft, rad/s.
const WHEEL_RAD_S: f32 = 4.2;
/// How long a puff takes from the chimney's mouth to gone, s.
const PUFF_S: f32 = 3.2;
/// How high a puff climbs in that time, m.
const PUFF_RISE_M: f32 = 2.4;

/// One baked mesh's row in `steam_props.ron`.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PropRow {
    pub model: String,
    pub part: String,
    pub texture: String,
    /// Where the mesh stands in its block, m.
    pub at: (f32, f32, f32),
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
                .ok_or_else(|| format!("steam_props.glb: no mesh {}", row.model))?;
            Ok((mesh, row))
        })
        .collect()
}

/// The part a block is drawn as.
fn part_of(material: Material) -> Option<&'static str> {
    Some(match material {
        Material::SteamBoiler => "steam_boiler",
        Material::SteamEngine => "steam_engine",
        _ => return None,
    })
}

/// A part's meshes, each with its material when it has a settlement
/// texture (the smoke takes the fire's) and where it stands.
type Part = Vec<(Handle<Mesh>, Option<Handle<StandardMaterial>>, Vec3)>;

/// The bake loaded once.
#[derive(Resource, Default)]
pub struct SteamLooks {
    parts: BTreeMap<String, Part>,
}

/// Load the bake once.
pub fn load_looks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
) {
    let baked = committed().unwrap_or_else(|e| panic!("steam_props: {e}"));
    let mut textures: BTreeMap<String, Handle<StandardMaterial>> = BTreeMap::new();
    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    for (mesh, row) in baked {
        let material = (row.texture != "smoke").then(|| {
            textures
                .entry(row.texture.clone())
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color_texture: Some(pbd_app::towns::texture(&assets, &row.texture)),
                        perceptual_roughness: if row.texture == "iron" { 0.6 } else { 0.92 },
                        ..default()
                    })
                })
                .clone()
        });
        parts.entry(row.part).or_default().push((
            meshes.add(mesh.to_mesh()),
            material,
            Vec3::new(row.at.0, row.at.1, row.at.2),
        ));
    }
    commands.insert_resource(SteamLooks { parts });
}

/// A block drawn: its cell and layer.
#[derive(Component)]
pub struct SteamView {
    pub at: (u32, u16),
    pub leaving: bool,
}

/// An engine's flywheel: the engine's record, and how far it has turned.
#[derive(Component)]
pub struct Flywheel {
    pub engine: u64,
    pub angle: f32,
}

/// One of a boiler's smoke puffs: the boiler's cell and layer, where the
/// chimney's mouth is in the block and where in its climb the puff starts.
#[derive(Component)]
pub struct Puff {
    pub boiler: (u32, u16),
    pub mouth: Vec3,
    pub phase: f32,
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

/// The rotation a block stands at: up along its cell's, turned by its cell.
fn standing(up: Vec3, cell: u32) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, up)
        * Quat::from_rotation_y((cell % 6) as f32 * std::f32::consts::FRAC_PI_3)
}

/// Where a puff is in its climb, `t` from 0 at the mouth to 1 gone: how
/// high above the mouth, m, and how big, as a share of its baked metre. It
/// swells as it climbs and thins to nothing at the top, so it never
/// appears or vanishes whole.
pub fn puff_pose(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let swell = 0.25 + 0.75 * t;
    let thin = ((1.0 - t) / 0.3).min(1.0) * (t / 0.1).min(1.0);
    (PUFF_RISE_M * t, swell * thin)
}

/// Keep the drawn blocks in step with the blocks near the eye; fade what
/// comes and goes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<SteamLooks>>,
    smoke: Option<Res<pbd_app::wildfire::fx::Looks>>,
    fine: Option<Res<PlanetFine>>,
    save: Res<WorldSave>,
    (cameras, frame, time): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
        Res<Time>,
    ),
    mut views: Query<(Entity, &mut SteamView, &mut Faded)>,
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
    let part = |name: &str| looks.parts.get(name).into_iter().flatten();
    for ((cell, layer), (material, up, at)) in wanted {
        let Some(body) = part_of(material) else {
            continue;
        };
        commands
            .spawn((
                Transform::from_translation(drawn(at)).with_rotation(standing(up, cell)),
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                SteamView {
                    at: (cell, layer),
                    leaving: false,
                },
            ))
            .with_children(|block| {
                for (mesh, material, at) in part(body) {
                    let Some(material) = material else { continue };
                    block.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(*at),
                    ));
                }
                if material == Material::SteamEngine {
                    for (mesh, wheel, at) in part("flywheel") {
                        let Some(wheel) = wheel else { continue };
                        block.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(wheel.clone()),
                            Transform::from_translation(*at),
                            Flywheel {
                                engine: record_id(cell, layer),
                                angle: 0.0,
                            },
                        ));
                    }
                }
                let Some(smoke) = smoke.as_ref().filter(|_| material == Material::SteamBoiler)
                else {
                    return;
                };
                let puffs: Vec<_> = part("smoke").collect();
                for (k, (mesh, _, mouth)) in puffs.iter().enumerate() {
                    block.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(smoke.smoke.clone()),
                        Transform::from_translation(*mouth).with_scale(Vec3::ZERO),
                        Visibility::Hidden,
                        bevy::light::NotShadowCaster,
                        Puff {
                            boiler: (cell, layer),
                            mouth: *mouth,
                            phase: k as f32 / puffs.len() as f32,
                        },
                    ));
                }
            });
    }
}

/// Whether the boiler at a cell and layer is seen steaming: the host knows
/// which firings burn; a joined game, which is not sent that, reads the
/// engines beside it.
fn steams(now: &PowerNow, save: &WorldSave, cell: u32, layer: u16) -> bool {
    if !save.joined() {
        return now.steaming.contains(&record_id(cell, layer));
    }
    pbd_core::roads::neighbours(cell).into_iter().any(|n| {
        material_at(save, n, layer) == Some(Material::SteamEngine)
            && now.shaft_speed(record_id(n, layer)) > 0.0
    })
}

/// Turn each flywheel with its engine's shaft and lift the smoke off each
/// steaming boiler. Cosmetic.
pub fn animate(
    now: Res<PowerNow>,
    save: Res<WorldSave>,
    time: Res<Time>,
    mut wheels: Query<(&mut Flywheel, &mut Transform), Without<Puff>>,
    mut puffs: Query<(&Puff, &mut Transform, &mut Visibility), Without<Flywheel>>,
) {
    let dt = time.delta_secs();
    for (mut wheel, mut transform) in &mut wheels {
        let rate = WHEEL_RAD_S * now.shaft_speed(wheel.engine);
        wheel.angle = (wheel.angle + rate * dt) % std::f32::consts::TAU;
        transform.rotation = Quat::from_rotation_z(wheel.angle);
    }
    let clock = time.elapsed_secs() / PUFF_S;
    for (puff, mut transform, mut visibility) in &mut puffs {
        if !steams(&now, &save, puff.boiler.0, puff.boiler.1) {
            *visibility = Visibility::Hidden;
            continue;
        }
        let (rise, size) = puff_pose((clock + puff.phase).fract());
        transform.translation = puff.mouth + Vec3::Y * rise;
        transform.scale = Vec3::splat(size);
        *visibility = Visibility::Inherited;
    }
}

/// Steam power's drawing.
pub fn plugin(app: &mut App) {
    app.add_systems(PostStartup, load_looks).add_systems(
        Update,
        (show, animate).run_if(resource_exists::<WorldSave>.and(resource_exists::<PowerNow>)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": both
    /// blocks, the flywheel and the smoke are drawn from the committed
    /// bake, in textures that exist, with texture coordinates, and the
    /// round bodies shaded smooth.
    #[test]
    fn the_steam_models_are_baked_textured_and_smooth() {
        let baked = committed().unwrap();
        for m in BLOCKS {
            let part = part_of(m).unwrap();
            assert!(baked.iter().any(|(_, r)| r.part == part), "{part} is baked");
        }
        for part in ["flywheel", "smoke"] {
            assert!(baked.iter().any(|(_, r)| r.part == part), "{part} is baked");
        }
        for (mesh, row) in &baked {
            let dir = pbd_app::paths::assets_dir().join("textures");
            let tex = if row.texture == "smoke" {
                dir.join("fire/smoke.png")
            } else {
                dir.join("settlement").join(format!("{}.png", row.texture))
            };
            assert!(tex.exists(), "{}: {}", row.model, tex.display());
            assert_eq!(
                mesh.uvs.len(),
                mesh.positions.len(),
                "{} is textured",
                row.model
            );
        }
        for name in [
            "steam_boiler_drum",
            "steam_boiler_chimney",
            "steam_flywheel",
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

    /// The flywheel is baked about its own axle, so turning its transform
    /// about z turns it in place: its rim is as far from the axle all round.
    #[test]
    fn the_flywheel_turns_about_its_own_axle() {
        let baked = committed().unwrap();
        let (mesh, _) = baked.iter().find(|(_, r)| r.part == "flywheel").unwrap();
        let reach = |f: fn(&[f32; 3]) -> f32| mesh.positions.iter().map(f).fold(f32::MIN, f32::max);
        let (right, left) = (reach(|p| p[0]), reach(|p| -p[0]));
        let (top, bottom) = (reach(|p| p[1]), reach(|p| -p[1]));
        for r in [left, top, bottom] {
            assert!((r - right).abs() < 0.02, "the rim is round its axle");
        }
    }

    /// A puff leaves the mouth small, swells as it climbs and is gone at
    /// the top: it never appears or vanishes whole.
    #[test]
    fn a_puff_swells_and_thins_away() {
        assert_eq!(puff_pose(0.0), (0.0, 0.0));
        assert_eq!(puff_pose(1.0).1, 0.0);
        let (low, small) = puff_pose(0.2);
        let (high, big) = puff_pose(0.6);
        assert!(high > low && big > small);
    }
}
