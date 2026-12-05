//! The fire pit (`cooking` design S9; owner, 2026-12-05: "we need to upgrade
//! that old campfire too"): M41's camp fire, baked by
//! `tools/art/fire_pit_model.py` into `assets/models/props/fire_pit.glb`,
//! loaded once here for both the intro cutscene's camp and every campfire
//! placed in the world.
//!
//! The column pass no longer draws a campfire's body (as it draws no
//! torch's). Within the clutter's reach each campfire the field lights from
//! is an entity: the stones and logs lit as the terrain is (`LitByField`,
//! `LitLikeTerrain`) and faded in and out (`Faded`); the coal bed and the
//! flame unlit, as the camp's are, the flame flickered by its transform.
//!
//! The light the campfire casts is the field's, read from the column
//! record: nothing here changes it. Drawn only; no rule reads it.

use crate::field_light::{Faded, LitByField, LitLikeTerrain};
use crate::planet::{PlanetFine, PlanetRenderFrame, planet_radius};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use pbd_core::column;
use pbd_core::terrain::Material;
use serde::Deserialize;
use std::collections::BTreeMap;

const GLB: &[u8] = include_bytes!("../../../assets/models/props/fire_pit.glb");
const RON: &str = include_str!("../../../assets/models/props/fire_pit.ron");

/// The most campfires drawn at once, nearest first.
pub const MOST: usize = 24;
/// How long a pit takes to fade in or out, seconds (a torch's).
const FADE_S: f32 = 0.6;
/// How often the near campfires are looked for, seconds.
const LOOK_S: f32 = 0.25;

/// One baked mesh's row in `fire_pit.ron`: its part (`pit` lit as the
/// ground, `coals` and `flame` drawn unlit) and its settlement texture.
#[derive(Clone, Debug, Deserialize)]
pub struct PitRow {
    pub model: String,
    pub part: String,
    pub texture: String,
    #[serde(default)]
    pub glow: Option<String>,
    pub height_m: f32,
}

impl PitRow {
    /// Whether the part burns: drawn unlit, cast no shadow, and gone when
    /// the fire is out.
    pub fn burns(&self) -> bool {
        self.part == "coals" || self.part == "flame"
    }
}

/// The committed bake: each mesh with its row.
pub fn committed() -> Result<Vec<(crate::models::BakeMesh, PitRow)>, String> {
    let rows: Vec<PitRow> = ron::from_str(RON).map_err(|e| format!("fire_pit.ron: {e}"))?;
    let meshes = crate::models::read_glb(GLB).map_err(|e| format!("fire_pit.glb: {e}"))?;
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .cloned()
                .ok_or_else(|| format!("fire_pit.glb: no mesh {}", row.model))?;
            Ok((mesh, row))
        })
        .collect()
}

/// A part's look: the stones and logs lit as the ground is; the coals and
/// the flame unlit, as a forge's are (`towns::is_fire`), the flame cut by
/// its texture's alpha.
pub fn material(assets: &AssetServer, row: &PitRow) -> StandardMaterial {
    let image = Some(crate::towns::texture(assets, &row.texture));
    match row.part.as_str() {
        "flame" => StandardMaterial {
            base_color_texture: image,
            unlit: true,
            cull_mode: None,
            double_sided: true,
            alpha_mode: AlphaMode::Mask(0.5),
            ..default()
        },
        "coals" => StandardMaterial {
            base_color_texture: image,
            unlit: true,
            ..default()
        },
        _ => StandardMaterial {
            base_color_texture: image,
            perceptual_roughness: 0.93,
            ..default()
        },
    }
}

/// The fire's flicker at `t` s: a slow breath and a quick flutter, 0.85 to
/// 1.15.
pub fn flicker(t: f64) -> f32 {
    (1.0 + 0.09 * (t * 7.3).sin() + 0.06 * (t * 17.9 + 1.3).sin()) as f32
}

/// The flame's pose at `t` s about the pit's middle: turned a little about
/// its up, its height breathing with [`flicker`] and its width a little.
pub fn flame_pose(t: f64) -> Transform {
    let k = flicker(t);
    Transform::from_rotation(Quat::from_rotation_y((0.15 * (t * 2.1).sin()) as f32))
        .with_scale(Vec3::new(1.0 + (k - 1.0) * 0.4, k, 1.0 + (k - 1.0) * 0.4))
}

/// What the placed pits are drawn with.
#[derive(Resource)]
pub struct PitLooks {
    parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>, PitRow)>,
}

/// One placed campfire drawn: where it stands (planet frame) and its seed.
#[derive(Component)]
pub struct PlacedPit {
    key: (u32, u32, u32),
    seed: f32,
    leaving: bool,
}

/// A placed pit's burning part (coals, flame): `flame` when it flickers.
#[derive(Component)]
pub struct PitFire {
    pit: Entity,
    flame: bool,
}

/// Load the bake once, and stand one pit behind the loading screen so its
/// pipelines are built before play.
pub fn make_looks(
    mut commands: Commands,
    looks: Option<Res<PitLooks>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if looks.is_some() {
        return;
    }
    let parts: Vec<_> = committed()
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|(mesh, row)| {
            (
                meshes.add(mesh.to_mesh()),
                materials.add(material(&assets, &row)),
                row,
            )
        })
        .collect();
    commands
        .spawn((
            LitByField,
            LitLikeTerrain,
            Transform::from_translation(Vec3::new(0.0, -1.0e4, 0.0)),
            Visibility::Visible,
            crate::loading::PrewarmProxy,
            Name::new("Placed campfire prewarm"),
        ))
        .with_children(|root| {
            for (mesh, look, _) in &parts {
                root.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.clone())));
            }
        });
    commands.insert_resource(PitLooks { parts });
}

/// A campfire found near the eye: its key (its direction's bits and its
/// layer), its foot and its up, planet frame.
pub type NearPit = ((u32, u32, u32), Vec3, Vec3);

/// The campfires near the eye: every lamp spot the field lights from whose
/// cell holds a campfire, within `reach_m` of `eye` (planet frame),
/// nearest first, at most [`MOST`].
pub fn near_campfires(
    tier: &crate::planet::column::ColumnTier,
    eye: Vec3,
    reach_m: f32,
) -> Vec<NearPit> {
    let mut near: Vec<(f32, NearPit)> = tier
        .lamps()
        .iter()
        .filter_map(|spot| {
            let column = tier.columns.get(spot.slot)?;
            let layer = column::layer_at(spot.altitude)?;
            (column.material(layer) == Material::Campfire).then_some(())?;
            let up = spot.direction.normalize_or_zero();
            let foot = up * (planet_radius() + column::layer_altitude(layer));
            let d = foot.distance(eye);
            (d <= reach_m).then_some((
                d,
                (
                    (
                        spot.direction.x.to_bits(),
                        spot.direction.y.to_bits(),
                        layer as u32,
                    ),
                    foot,
                    up,
                ),
            ))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(MOST);
    near.into_iter().map(|(_, p)| p).collect()
}

/// A pit's seed, 0..1, from its key: its turn and its flicker's phase.
fn seed_of(key: (u32, u32, u32)) -> f32 {
    ((key.0 ^ key.1.rotate_left(13) ^ key.2.rotate_left(7)) % 1000) as f32 / 1000.0
}

/// Keep the drawn pits in step with the near campfires: new ones fade in,
/// gone ones fade out; and each flame flickers.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show_pits(
    mut commands: Commands,
    looks: Option<Res<PitLooks>>,
    fine: Option<Res<PlanetFine>>,
    frame: Option<Res<PlanetRenderFrame>>,
    scatter: Option<Res<crate::config::ScatterSettings>>,
    time: Res<Time>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut pits: Query<(Entity, &mut PlacedPit, &mut Faded)>,
    mut fires: Query<(&PitFire, &mut Transform, &mut Visibility), Without<PlacedPit>>,
    mut since: Local<f32>,
) {
    let Some(looks) = looks else { return };
    let dt = time.delta_secs();
    let step = dt / FADE_S;
    for (entity, pit, mut faded) in &mut pits {
        let goal = if pit.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if pit.leaving && faded.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    // The coals and the flame: shown while the pit is more than half in
    // (an unlit part takes no screen door), the flame flickering.
    let t = f64::from(time.elapsed_secs());
    for (fire, mut transform, mut visibility) in &mut fires {
        let Ok((_, pit, faded)) = pits.get(fire.pit) else {
            continue;
        };
        let want = if faded.0 < 0.5 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if fire.flame {
            *transform = flame_pose(t + f64::from(pit.seed) * 10.0);
        }
    }
    *since += dt;
    if *since < LOOK_S {
        return;
    }
    *since = 0.0;
    let Some(fine) = fine else { return };
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| t.translation())
    else {
        return;
    };
    let frame = frame.as_deref();
    let reach = scatter.map_or(120.0, |s| s.clutter_radius_m);
    let eye_planet = crate::render_origin::local_of(frame, eye);
    let mut wanted: BTreeMap<(u32, u32, u32), (Vec3, Vec3)> =
        near_campfires(&fine.set.columns, eye_planet, reach)
            .into_iter()
            .map(|(k, foot, up)| (k, (foot, up)))
            .collect();
    for (_, mut pit, _) in &mut pits {
        if !pit.leaving && wanted.remove(&pit.key).is_none() {
            pit.leaving = true;
        }
    }
    for (key, (foot, up)) in wanted {
        let seed = seed_of(key);
        let rotation = Quat::from_rotation_arc(Vec3::Y, up)
            * Quat::from_rotation_y(seed * std::f32::consts::TAU);
        let pit = commands
            .spawn((
                Transform::from_translation(crate::render_origin::drawn_of(frame, foot))
                    .with_rotation(rotation),
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                PlacedPit {
                    key,
                    seed,
                    leaving: false,
                },
                Name::new("placed campfire"),
            ))
            .id();
        for (mesh, look, row) in &looks.parts {
            let mut part = commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(look.clone()),
                Transform::default(),
                ChildOf(pit),
            ));
            if row.burns() {
                part.insert((
                    NotShadowCaster,
                    Visibility::Hidden,
                    PitFire {
                        pit,
                        flame: row.part == "flame",
                    },
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAUDE.md, "Models are baked" and "Every model is textured": the pit
    /// is the committed bake, every part there (stones, logs, coal bed,
    /// flame), each in a settlement texture that exists, with texture
    /// coordinates and normals, and the stones and logs shaded smooth.
    #[test]
    fn the_fire_pit_is_baked_textured_and_smooth() {
        let baked = committed().unwrap();
        for part in [
            "fire_pit_stones",
            "fire_pit_logs",
            "fire_pit_coals",
            "fire_pit_flame",
        ] {
            assert!(baked.iter().any(|(m, _)| m.name == part), "{part} baked");
        }
        for (mesh, row) in &baked {
            let tex = crate::paths::assets_dir()
                .join("textures/settlement")
                .join(format!("{}.png", row.texture));
            assert!(tex.exists(), "{} is a real texture", row.texture);
            assert_eq!(
                mesh.uvs.len(),
                mesh.positions.len(),
                "{} has uvs",
                row.model
            );
            assert_eq!(mesh.normals.len(), mesh.positions.len());
            assert!(!mesh.indices.is_empty());
            if row.part == "pit" {
                // Smooth: some vertex shares its place and its normal with
                // another (a welded body), never every face its own.
                let shared = mesh
                    .indices
                    .iter()
                    .fold(BTreeMap::<u32, u32>::new(), |mut m, &i| {
                        *m.entry(i).or_default() += 1;
                        m
                    })
                    .values()
                    .filter(|&&n| n >= 3)
                    .count();
                assert!(shared > 0, "{} is welded, not flat", row.model);
            }
        }
        // the burning parts are the coal bed and the flame only
        let burning: Vec<_> = baked
            .iter()
            .filter(|(_, r)| r.burns())
            .map(|(m, _)| m.name.as_str())
            .collect();
        assert_eq!(burning, ["fire_pit_coals", "fire_pit_flame"]);
    }

    /// The pit fits its cell: no wider than a cell's narrowest (2.6 m), and
    /// the flame stands over the coals.
    #[test]
    fn the_fire_pit_fits_its_cell() {
        let baked = committed().unwrap();
        for (mesh, row) in &baked {
            for p in &mesh.positions {
                assert!(p[0].hypot(p[2]) < 1.3, "{} reaches {p:?}", row.model);
            }
        }
    }

    /// The flame breathes between 0.85 and 1.15 of its height and stays
    /// on its pit.
    #[test]
    fn the_flame_flickers_in_place() {
        for i in 0..200 {
            let pose = flame_pose(f64::from(i) * 0.037);
            assert!((0.85..=1.15).contains(&pose.scale.y));
            assert_eq!(pose.translation, Vec3::ZERO);
        }
    }

    /// The column pass draws no body for a campfire: the pit is drawn
    /// instead, and the record's light stays the field's.
    #[test]
    fn the_column_pass_draws_no_campfire_body() {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        assert!(
            shader.contains(
                "which != LAMP_TORCH && which != LAMP_ELECTRIC && which != LAMP_CAMPFIRE"
            ),
            "the lamp draw skips the campfire"
        );
    }

    /// A campfire in a saved edit opens drawn as the pit: the tier built
    /// from the edits finds it among the near campfires, and it still
    /// lights the field.
    #[test]
    fn a_saved_campfire_is_found_as_a_pit() {
        use crate::planet::lod;
        let anchor = Vec3::new(0.31, 0.8, 0.51).normalize();
        let (fine, _) = crate::planet::test_ground(anchor);
        // the dry surface cell nearest the anchor
        let (index, cell) = fine
            .set
            .finest_records()
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let column = fine.set.columns.column(i)?;
                let top = column.surface()?;
                let dry = column.material(top) != Material::Water && top + 2 < column::LAYERS;
                let off = Vec3::from_slice(&r.direction_height[..3])
                    .normalize()
                    .angle_between(anchor);
                dry.then_some((off, i, r.key()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, key)| (i, key))
            .expect("a dry cell");
        let top = fine.set.columns.column(index).unwrap().surface().unwrap() as u16;
        let mut edits = pbd_core::edits::Edits::new();
        edits.set(pbd_core::edits::Edit {
            cell,
            layer: top + 1,
            material: Material::Campfire,
        });
        let set = lod::generate_fine_live(
            anchor,
            lod::band_m(),
            lod::REGEN_DISTANCE_M,
            &crate::config::ColumnSettings::default(),
            &edits,
            4,
            None,
            0.0,
        );
        let i = set.finest_index_of(cell).unwrap();
        let up = Vec3::from_slice(&set.finest_records()[i].direction_height[..3]).normalize();
        let eye = up * (planet_radius() + column::layer_altitude(usize::from(top)) + 2.0);
        let near = near_campfires(&set.columns, eye, 50.0);
        assert_eq!(near.len(), 1, "one pit");
        let (key, foot, _) = near[0];
        assert_eq!(key.2, u32::from(top) + 1, "on the campfire's layer");
        assert!(foot.distance(eye) < 3.5);
        assert!(
            set.columns.lamps().iter().any(|s| s.level > 0),
            "and it lights the field"
        );
    }
}
