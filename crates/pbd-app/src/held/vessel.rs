//! A bucket or a watering can in hand (`crop-water` design 12): the baked
//! models of `tools/art/vessel_models.py` (`held_vessels.glb`), drawn in the
//! approved hand when one is the selected hotbar item, in the variant of
//! its fill: the bucket empty, of water or of sea water, the can empty or
//! full.
//!
//! It is held as the lantern is (`super::light`): the pickaxe's fist closed
//! on the bail or the handle, the vessel hanging under it with the eye's
//! up, at the hold in `held.ron`'s `vessel`. Like a light it is held, not
//! worked (`dual-wield` 3c): beside a tool in the tool slot it is in the
//! left hand, mirrored, and the left button keeps the tool; with none it is
//! in the right and the fist is put away.
//!
//! Each part is unlit with a light fixed in its own frame baked into its
//! vertex colours, and the field's light at the eye laid over it
//! (`light_held`), as the tools, the torch and the weapons are: in shade or
//! at night it is as dark as the ground. Drawn only: no rule reads it.

use super::light::{Hold, hold_rest, item_frame};
use super::{
    HandShading, Held, HeldConfig, HeldMaterials, Texture, hand_colours, hand_image, hand_mesh,
    models, seated_afloat,
};
use crate::carried_light::HeldItem;
use crate::fish::ToolSlot;
use crate::walking::{WalkingCamera, WalkingReadout};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use pbd_core::farming::water::Vessel;
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Tool};
use serde::{Deserialize, Serialize};

/// The baked file.
const VESSELS_GLB: &[u8] = include_bytes!("../../../../assets/models/props/held_vessels.glb");

/// How a bucket or a can is held (`held.ron`'s `vessel`): the fist on its
/// bail, eye space m, the bail's way, and the breath and idle swing at rest.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct VesselHold {
    pub hold: Hold,
    /// Up and down at rest, m.
    pub breathe_m: f32,
    /// The idle swing under the fist, rad.
    pub swing_rad: f32,
}

impl Default for VesselHold {
    fn default() -> Self {
        Self {
            hold: Hold {
                grip: [0.4, -0.1, -0.64],
                up: [-0.7, -0.05, 1.0],
            },
            breathe_m: 0.003,
            swing_rad: 0.02,
        }
    }
}

impl VesselHold {
    pub fn validate(&self) -> Result<(), String> {
        if Vec3::from(self.hold.up).length() < 1e-3
            || !Vec3::from(self.hold.grip).is_finite()
            || !(0.0..0.05).contains(&self.breathe_m)
            || !(0.0..0.3).contains(&self.swing_rad)
        {
            return Err(
                "held.vessel: a grip, a way, a breath of 0..0.05 m and a swing of 0..0.3 rad"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Each look and the baked meshes it is drawn from, with their textures.
pub const LOOKS: [(Good, &[(&str, &str)]); 5] = [
    (
        Good::BUCKET,
        &[("bucket", "barrel"), ("bucket_bail", "rope")],
    ),
    (
        Good::WATER_BUCKET,
        &[
            ("bucket", "barrel"),
            ("bucket_bail", "rope"),
            ("bucket_water", "still_water"),
        ],
    ),
    (
        Good::SEA_BUCKET,
        &[
            ("bucket", "barrel"),
            ("bucket_bail", "rope"),
            ("bucket_sea", "sea_water"),
        ],
    ),
    (
        Good::WATERING_CAN,
        &[
            ("can", "barrel"),
            ("can_handle", "timber"),
            ("can_spout", "plank"),
            ("can_rose", "iron"),
        ],
    ),
    (
        Good::FULL_WATERING_CAN,
        &[
            ("can", "barrel"),
            ("can_handle", "timber"),
            ("can_spout", "plank"),
            ("can_rose", "iron"),
            ("can_water", "still_water"),
        ],
    ),
];

/// The look a slot's item is drawn as, if it is a bucket or a can.
pub fn vessel_of(item: Item) -> Option<Good> {
    match item {
        Item::Good(good) if Vessel::of(good).is_some() => Some(good),
        _ => None,
    }
}

/// The meshes of the baked file, by name, with a light fixed in their own
/// frame baked into vertex colours (the weapons' `held_mesh`), so they
/// read round under an unlit material.
pub fn baked() -> Vec<(String, Mesh)> {
    let meshes =
        crate::models::read_glb(VESSELS_GLB).unwrap_or_else(|e| panic!("held_vessels.glb: {e}"));
    let l = Vec3::new(0.45, 0.8, 0.4).normalize();
    meshes
        .iter()
        .map(|m| {
            let colours: Vec<[f32; 4]> = m
                .normals
                .iter()
                .map(|n| {
                    let k = 0.55 + 0.45 * Vec3::from(*n).dot(l).max(0.0);
                    [k, k, k, 1.0]
                })
                .collect();
            (
                m.name.clone(),
                m.to_mesh()
                    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours),
            )
        })
        .collect()
}

/// A vessel in hand: its good, its rest pose, its fist and its hanging
/// frame (which swings).
#[derive(Component)]
pub struct HeldVesselView {
    good: Good,
    rest: Transform,
    fist: Vec3,
}

/// The vessel under its bail, which swings a little.
#[derive(Component)]
pub(super) struct VesselSwing(Transform);

/// Build each look and its hand once the tools are built, hidden.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_vessels(
    mut commands: Commands,
    settings: Res<HeldConfig>,
    assets: Option<Res<AssetServer>>,
    cameras: Query<Entity, With<WalkingCamera>>,
    existing: Query<(), With<HeldVesselView>>,
    held_materials: Option<ResMut<HeldMaterials>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(mut held_materials), Some(camera)) = (held_materials, cameras.iter().next()) else {
        return;
    };
    if !existing.is_empty() {
        return;
    }
    let s = &settings.0;
    let unlit = |texture: Option<Handle<Image>>| StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: texture,
        unlit: true,
        fog_enabled: false,
        // Mirrored into the left hand its faces turn, and the inside of a
        // bucket is seen: drawn from both sides.
        cull_mode: None,
        double_sided: true,
        ..default()
    };
    let mut lit = Vec::new();
    let hand_materials: Vec<Handle<StandardMaterial>> = Texture::ALL
        .iter()
        .map(|&t| {
            let m = materials.add(StandardMaterial {
                double_sided: false,
                ..unlit(Some(images.add(hand_image(t))))
            });
            lit.push(m.clone());
            m
        })
        .collect();
    let baked: std::collections::BTreeMap<String, Handle<Mesh>> = baked()
        .into_iter()
        .map(|(name, mesh)| (name, meshes.add(mesh)))
        .collect();
    let mut by_texture: std::collections::BTreeMap<&'static str, Handle<StandardMaterial>> =
        Default::default();
    let all = models();
    let pick = all.get(Tool::Pickaxe);
    let built = super::meshes(pick, all.spacing, &all.hand, s.stroke.sleeve_extra);
    let fist_tool = pick
        .rest()
        .compute_affine()
        .inverse()
        .transform_point3(pick.fist.into());
    let (rest, fist) = hold_rest(pick, s.vessel.hold);
    let up_tool = rest.rotation.inverse() * Vec3::Y;
    for (good, parts) in LOOKS {
        let arm = commands
            .spawn((Name::new("arm"), Transform::IDENTITY, Visibility::Inherited))
            .id();
        let holder = commands
            .spawn((
                Name::new(format!("{} in hand", good.code())),
                Held {
                    tool: Tool::Pickaxe,
                    rest,
                    fist,
                    wrist: built.wrist,
                    arm,
                    dirt: None,
                    bare: None,
                    site: None,
                },
                HeldVesselView { good, rest, fist },
                rest,
                Visibility::Hidden,
            ))
            .id();
        // Hung under the fist with the eye's up, as the lantern is.
        let frame = item_frame(fist_tool, pick.scale, Some(up_tool));
        let item = commands
            .spawn((
                Name::new("item"),
                frame,
                VesselSwing(frame),
                Visibility::Inherited,
            ))
            .id();
        for &(mesh, texture) in parts {
            let Some(mesh) = baked.get(mesh).cloned() else {
                warn!("held_vessels.glb has no mesh {mesh}");
                continue;
            };
            let material = by_texture
                .entry(texture)
                .or_insert_with(|| {
                    let texture = assets.as_deref().map(|a| crate::towns::texture(a, texture));
                    let m = materials.add(unlit(texture));
                    lit.push(m.clone());
                    m
                })
                .clone();
            let child = commands
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    NotShadowCaster,
                ))
                .id();
            commands.entity(item).add_child(child);
        }
        commands.entity(holder).add_children(&[item, arm]);
        let light = s.hand_light;
        for (on_arm, set) in [(false, &built.hand), (true, &built.arm)] {
            for texture in Texture::ALL {
                let part = &set[texture.index()];
                if part.positions.is_empty() {
                    continue;
                }
                let normals: Vec<Vec3> = part.normals.iter().map(|n| Vec3::from(*n)).collect();
                let tint: Vec<[f32; 3]> = part.flush.iter().map(|f| all.hand.tint(*f)).collect();
                let colours = hand_colours(&normals, &part.shade, &tint, rest.rotation, &light);
                let child = commands
                    .spawn((
                        Name::new(if on_arm { "arm part" } else { "hand part" }),
                        Mesh3d(meshes.add(hand_mesh(part, colours))),
                        MeshMaterial3d(hand_materials[texture.index()].clone()),
                        Transform::IDENTITY,
                        Visibility::Inherited,
                        NotShadowCaster,
                        HandShading {
                            holder,
                            on_arm,
                            normals,
                            shade: part.shade.clone(),
                            tint,
                            lit_at: None,
                        },
                    ))
                    .id();
                commands
                    .entity(if on_arm { arm } else { holder })
                    .add_child(child);
            }
        }
        commands.entity(camera).add_child(holder);
    }
    held_materials.0.extend(lit);
}

/// Show the vessel in the selected slot in the variant of its fill, at rest
/// under the fist with a breath and a small idle swing.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn hold_vessels(
    settings: Res<HeldConfig>,
    item: Res<HeldItem>,
    tools: Res<ToolSlot>,
    walking: Option<Res<WalkingReadout>>,
    aboard: Option<Res<crate::vehicles::Aboard>>,
    view: Option<Res<crate::vehicles::view::VehicleView>>,
    vehicles: Query<&crate::vehicles::Vehicle>,
    time: Res<Time>,
    mut holders: Query<(&HeldVesselView, &mut Transform, &mut Visibility)>,
    mut swings: Query<(&VesselSwing, &mut Transform), Without<HeldVesselView>>,
) {
    let on_foot = walking.is_some_and(|w| w.active)
        || seated_afloat(aboard.as_deref(), view.as_deref(), &vehicles);
    let good = item.0.and_then(vessel_of).filter(|_| on_foot);
    // In the left hand beside a tool (`super::left_handed`).
    let left = tools.held().is_some();
    let s = settings.0.vessel;
    let t = time.elapsed_secs();
    let breath = s.breathe_m * (t * 1.7).sin();
    for (view, mut transform, mut visibility) in &mut holders {
        let shown = good == Some(view.good);
        let want = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
        if !shown {
            continue;
        }
        let pose = super::HeldPose {
            shift: Vec3::Y * breath,
            ..default()
        };
        let mut posed = pose.apply(view.rest, view.fist);
        if left {
            let q = posed.rotation;
            posed.translation.x = -posed.translation.x;
            posed.rotation = Quat::from_xyzw(q.x, -q.y, -q.z, q.w);
            posed.scale.x = -posed.scale.x;
        }
        if *transform != posed {
            *transform = posed;
        }
    }
    for (swing, mut transform) in &mut swings {
        let turn = Quat::from_rotation_x(s.swing_rad * (t * 1.3).sin());
        let want = Transform {
            rotation: swing.0.rotation * turn,
            ..swing.0
        };
        if *transform != want {
            *transform = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::HeldConfig;

    /// Every look names meshes the baked file has, each a sound shape with
    /// normals and UVs; every bucket and can good has a look and is held,
    /// not worked; only a full vessel shows water, the sea's its own.
    #[test]
    fn every_vessel_has_a_baked_look() {
        let baked = baked();
        for (good, parts) in LOOKS {
            assert!(Vessel::of(good).is_some(), "{}", good.code());
            for (name, _) in parts {
                let (_, mesh) = baked
                    .iter()
                    .find(|(n, _)| n == name)
                    .unwrap_or_else(|| panic!("held_vessels.glb has {name}"));
                assert!(mesh.count_vertices() > 3, "{name}");
                assert!(mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_some(), "{name}");
                assert!(mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some(), "{name}");
            }
        }
        for good in [
            Good::BUCKET,
            Good::WATER_BUCKET,
            Good::SEA_BUCKET,
            Good::WATERING_CAN,
            Good::FULL_WATERING_CAN,
        ] {
            assert!(LOOKS.iter().any(|(g, _)| *g == good), "{}", good.code());
            assert!(super::super::left_handed(Item::Good(good)), "held");
            assert!(!super::super::works_left(Item::Good(good)), "not worked");
        }
        let water = |good: Good| -> Vec<&str> {
            LOOKS
                .iter()
                .find(|(g, _)| *g == good)
                .map(|(_, p)| {
                    p.iter()
                        .map(|(_, t)| *t)
                        .filter(|t| t.ends_with("water"))
                        .collect()
                })
                .unwrap_or_default()
        };
        assert!(water(Good::BUCKET).is_empty());
        assert!(water(Good::WATERING_CAN).is_empty());
        assert_eq!(water(Good::WATER_BUCKET), ["still_water"]);
        assert_eq!(water(Good::SEA_BUCKET), ["sea_water"]);
        assert_eq!(water(Good::FULL_WATERING_CAN), ["still_water"]);
    }

    /// The selected vessel's look, and only it, is shown in hand: in the
    /// right hand alone, mirrored into the left beside a tool; anything
    /// else shows none.
    #[test]
    fn the_selected_vessel_is_shown_in_hand() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<HeldConfig>()
            .insert_resource(HeldItem(Some(Item::Good(Good::WATER_BUCKET))))
            .init_resource::<ToolSlot>()
            .insert_resource(WalkingReadout {
                active: true,
                ..default()
            })
            .add_systems(Update, hold_vessels);
        let rest = Transform::from_xyz(0.3, -0.2, -0.5);
        let views: Vec<(Good, Entity)> = LOOKS
            .iter()
            .map(|(good, _)| {
                let e = app
                    .world_mut()
                    .spawn((
                        HeldVesselView {
                            good: *good,
                            rest,
                            fist: rest.translation,
                        },
                        rest,
                        Visibility::Hidden,
                    ))
                    .id();
                (*good, e)
            })
            .collect();
        let shown = |app: &App| -> Vec<Good> {
            views
                .iter()
                .filter(|(_, e)| app.world().get::<Visibility>(*e) == Some(&Visibility::Inherited))
                .map(|(g, _)| *g)
                .collect()
        };
        let x_of = |app: &App, good: Good| {
            let e = views.iter().find(|(g, _)| *g == good).map(|(_, e)| *e);
            app.world()
                .get::<Transform>(e.expect("a view"))
                .map_or(0.0, |t| t.translation.x)
        };
        app.update();
        assert_eq!(shown(&app), [Good::WATER_BUCKET]);
        assert!(x_of(&app, Good::WATER_BUCKET) > 0.0, "the right hand");
        app.world_mut().resource_mut::<HeldItem>().0 = Some(Item::Good(Good::FULL_WATERING_CAN));
        {
            let mut tools = app.world_mut().resource_mut::<ToolSlot>();
            assert!(tools.0.hold(Tool::Pickaxe) || tools.0.held() == Some(Tool::Pickaxe));
        }
        app.update();
        assert_eq!(shown(&app), [Good::FULL_WATERING_CAN]);
        assert!(
            x_of(&app, Good::FULL_WATERING_CAN) < 0.0,
            "the left, beside the tool"
        );
        app.world_mut().resource_mut::<HeldItem>().0 = Some(Item::Good(Good::FERTILIZER));
        app.update();
        assert!(shown(&app).is_empty());
    }
}
