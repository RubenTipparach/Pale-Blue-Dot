//! The intro cutscene's camp and its rooms (`intro-cutscene` design 30):
//! the bedroll under the sleeper when none is laid and M41's fire pit
//! beside it (`tools/art/fire_pit_model.py`), placed in the camp's frame;
//! the fire's flicker and its light; and the cabin sealed from the world
//! while the camera is in it, its light and its sound its own.

use bevy::math::DVec3;
use bevy::prelude::*;

use super::intro::{IntroCutscene, IntroState};
use super::intro_models::{PartRow, parts};
use super::intro_shots::{self as shots, Camp, VOYAGE_AT};

const FIRE_GLB: &[u8] = include_bytes!("../../../../assets/models/props/fire_pit.glb");
const FIRE_RON: &str = include_str!("../../../../assets/models/props/fire_pit.ron");

/// The camp's root, placed at the camp each frame.
#[derive(Component)]
pub struct IntroCamp;

/// The fire's flame, flickered.
#[derive(Component)]
pub struct IntroFlame;

/// Where the camp's things stand, camp frame (m; y the ground there over
/// the camp's origin): the fire pit's middle, and the bedroll's when the
/// cutscene lays its own.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct IntroCampSpot {
    pub fire: DVec3,
    pub bedroll: Option<DVec3>,
}

/// The bedroll's middle when the cutscene lays one, camp frame: under the
/// sleeper, whose head is at `x` 0.9 and who lies back along `-x` (as a
/// laid bedroll's middle is 0.8 m behind the pillow).
const BEDROLL_AT: DVec3 = DVec3::new(0.1, 0.0, 0.0);

/// The fire pit's places, camp frame, best first: beyond the sleeper from
/// the Asleep shot's camera, clear of the bedroll, so it is in that frame.
const FIRE_SPOTS: [DVec3; 6] = [
    DVec3::new(-0.6, 0.0, -1.9),
    DVec3::new(0.8, 0.0, -2.0),
    DVec3::new(-1.9, 0.0, -1.2),
    DVec3::new(-0.6, 0.0, 2.0),
    DVec3::new(-2.2, 0.0, 0.6),
    DVec3::new(2.3, 0.0, -1.0),
];

/// How far the ground under the pit may stand from its middle's, m: one
/// cell's step under it would bury a stone or float one.
const FLAT_M: f64 = 0.12;

/// The fire's light (a carried light at the flame): warm, its power and
/// reach, m.
const FIRE_RGB: [f32; 3] = [1.0, 0.6, 0.26];
const FIRE_POWER: f32 = 0.6;
const FIRE_REACH_M: f32 = 8.0;
/// The light's height over the pit, m.
const FIRE_LIGHT_Y: f64 = 0.45;

/// The fire's flicker at `t` s: a slow breath and a quick flutter, 0.85 to
/// 1.15.
pub fn flicker(t: f64) -> f32 {
    (1.0 + 0.09 * (t * 7.3).sin() + 0.06 * (t * 17.9 + 1.3).sin()) as f32
}

/// Whether the fire burns at `t`: the opening's night, until the cut into
/// the cabin; out by the morning.
pub fn burning(t: f64) -> bool {
    t < shots::ABOARD_AT
}

/// The camp's spots: the pit's first place whose ground is flat round it,
/// as `ground` (a planet point's ground in the camp's frame) says.
pub fn spots(camp: &Camp, laid: bool, ground: impl Fn(DVec3) -> f64) -> IntroCampSpot {
    // heights from the ground under the sleeper's feet, which the walker
    // stood on: the generator's ground and the walker's agree there
    let feet = ground(camp.at(DVec3::ZERO));
    let ground = |p: DVec3| ground(p) - feet;
    let flat = |c: DVec3| {
        let h = ground(camp.at(c));
        let ok = (0..6).all(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 6.0;
            let p = c + DVec3::new(a.cos() * 0.75, 0.0, a.sin() * 0.75);
            (ground(camp.at(p)) - h).abs() < FLAT_M
        });
        // no cell's wall standing over it near by: the fire's light at a
        // wall a metre off burns it white (the salmon panel of round 6)
        let open = [1.4, 2.2].iter().all(|r| {
            (0..12).all(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 12.0;
                let p = c + DVec3::new(a.cos() * r, 0.0, a.sin() * r);
                ground(camp.at(p)) - h < FLAT_M
            })
        });
        (ok, open, h)
    };
    let tried: Vec<(DVec3, (bool, bool, f64))> =
        FIRE_SPOTS.iter().map(|c| (*c, flat(*c))).collect();
    let fire = tried
        .iter()
        .find(|(_, (ok, open, _))| *ok && *open)
        .or_else(|| tried.iter().find(|(_, (ok, _, _))| *ok))
        .copied()
        .map_or_else(
            || {
                DVec3::new(
                    FIRE_SPOTS[0].x,
                    ground(camp.at(FIRE_SPOTS[0])),
                    FIRE_SPOTS[0].z,
                )
            },
            |(c, (_, _, h))| DVec3::new(c.x, h, c.z),
        );
    let bedroll =
        (!laid).then(|| DVec3::new(BEDROLL_AT.x, ground(camp.at(BEDROLL_AT)), BEDROLL_AT.z));
    IntroCampSpot { fire, bedroll }
}

/// Spawn the camp's root (hidden until placed): the fire pit, its coals and
/// flame, and the bedroll when the cutscene lays its own.
pub fn spawn(
    commands: &mut Commands,
    spot: IntroCampSpot,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let root = commands
        .spawn((
            IntroCamp,
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            Visibility::Hidden,
            pbd_app::field_light::LitByField,
            pbd_app::field_light::LitLikeTerrain,
        ))
        .id();
    let fire = Transform::from_translation(spot.fire.as_vec3());
    for (mesh, row) in parts(FIRE_GLB, FIRE_RON, "fire_pit") {
        let look = fire_material(assets, &row);
        let mut piece = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            fire,
            ChildOf(root),
        ));
        if row.part == "flame" {
            piece.insert((IntroFlame, bevy::light::NotShadowCaster));
        }
        if row.part == "coals" {
            piece.insert(bevy::light::NotShadowCaster);
        }
    }
    if let Some(at) = spot.bedroll {
        commands.spawn((
            Mesh3d(meshes.add(super::survival_places::bedroll_mesh())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(pbd_app::towns::texture(assets, "bedroll")),
                perceptual_roughness: 0.95,
                ..default()
            })),
            // its head (-z) toward the pillow, along the camp's x
            Transform::from_translation(at.as_vec3()).looking_to(Vec3::X, Vec3::Y),
            ChildOf(root),
        ));
    }
}

/// A fire pit part's look: the stones and logs lit as the ground is; the
/// coals and the flame unlit, as a forge's are (`towns::is_fire`), the
/// flame cut by its texture's alpha.
fn fire_material(assets: &AssetServer, row: &PartRow) -> StandardMaterial {
    let image = Some(pbd_app::towns::texture(assets, &row.texture));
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

/// Place the camp in its frame each frame, after the render origin's
/// rebase, as the cabin is; shown at the camp's shots (the opening outside
/// the cabin, the morning), the flame only while the fire burns.
#[allow(clippy::type_complexity)]
pub fn place(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut roots: Query<(&mut Transform, &mut Visibility), (With<IntroCamp>, Without<IntroFlame>)>,
    mut flames: Query<(&mut Transform, &mut Visibility), (With<IntroFlame>, Without<IntroCamp>)>,
    spot: Option<Res<IntroCampSpot>>,
) {
    let Some(camp) = intro.camp().filter(|_| intro.driving()) else {
        return;
    };
    let t = intro.shown_t();
    let morning = matches!(intro.after_shot(), Some(shots::After::Morning { .. }));
    let outside = (t < VOYAGE_AT && !shots::frame(camp, t).cabin) || morning;
    for (mut transform, mut shown) in &mut roots {
        transform.translation = super::intro::render_of(camp.at(DVec3::ZERO), &physics, &render);
        transform.rotation = camp.turn().as_quat();
        let want = if outside {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
    let lit = burning(t) && !morning;
    let base = spot.map_or(Vec3::ZERO, |s| s.fire.as_vec3());
    for (mut transform, mut shown) in &mut flames {
        let k = flicker(t);
        transform.translation = base;
        transform.rotation = Quat::from_rotation_y((0.15 * (t * 2.1).sin()) as f32);
        transform.scale = Vec3::new(1.0 + (k - 1.0) * 0.4, k, 1.0 + (k - 1.0) * 0.4);
        let want = if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
}

/// The fire's light at `t`, planet frame, while it burns: a carried light
/// over the pit, flickering (CLAUDE.md, "Mockups are lit at night": the
/// camp is lit by its own fire).
pub fn fire_light(
    camp: &Camp,
    spot: &IntroCampSpot,
    t: f64,
) -> Option<(pbd_core::light::Carried, f32)> {
    burning(t).then(|| {
        let k = flicker(t) * FIRE_POWER;
        (
            pbd_core::light::Carried {
                at: camp.at(spot.fire + DVec3::Y * FIRE_LIGHT_Y).as_vec3(),
                colour: FIRE_RGB.map(|c| c * k),
            },
            FIRE_REACH_M,
        )
    })
}

/// The camera is in the cabin: Aboard and the question.
pub fn in_cabin(intro: &IntroCutscene) -> bool {
    let Some(camp) = intro.camp().filter(|_| intro.driving()) else {
        return false;
    };
    let t = intro.shown_t();
    (t < VOYAGE_AT && shots::frame(camp, t).cabin)
        || matches!(intro.after_shot(), Some(shots::After::Question { .. }))
}

/// Seal the cabin from the world while the camera is in it (design 30): no
/// outside light (the field's sky and lamps, Bevy's ambient and its sun)
/// and no outside sound (the beds and the world's placed loops). The
/// vortex is sealed from the world's sound and its light too (design 55):
/// its flyers are lit by the core and the streaks alone. The sun is given
/// back as the game has it when the camera leaves the cabin.
pub fn seal(
    intro: Res<IntroCutscene>,
    mut view: ResMut<pbd_app::field_light::SealedView>,
    env: Option<ResMut<pbd_app::audio::Environment>>,
    mut suns: Query<&mut DirectionalLight, With<super::scene::SunLight>>,
    mut dimmed: Local<bool>,
) {
    let cabin = intro.state == IntroState::Playing && in_cabin(&intro);
    let quiet = cabin
        || (intro.state == IntroState::Playing
            && matches!(intro.after_shot(), Some(shots::After::Vortex { .. })));
    if view.0 != quiet {
        view.0 = quiet;
    }
    if let Some(mut env) = env
        && env.sealed != quiet
    {
        env.sealed = quiet;
    }
    if cabin {
        for mut light in &mut suns {
            if light.illuminance != 0.0 {
                light.illuminance = 0.0;
            }
        }
        *dimmed = true;
    } else if std::mem::take(&mut *dimmed) {
        // as `intro_worlds::restore_light` gives it back
        for mut light in &mut suns {
            light.illuminance = 15_000.0;
        }
    }
}

/// How long the cutscene's night fill takes to ease in or out, s.
pub const INTRO_FILL_EASE_S: f32 = 1.5;

/// The night fill the cutscene wants (`intro-cutscene` design 36): `fill`
/// while it drives the camera over home (the black hold too, so it is whole
/// when the picture fades in); none at a far world and in play.
pub fn fill_wanted(driving: bool, at_far_world: bool, fill: f32) -> f32 {
    if driving && !at_far_world { fill } else { 1.0 }
}

/// The fill eased toward `wanted` by at most `step`.
pub fn ease_fill(now: f32, wanted: f32, step: f32) -> f32 {
    now + (wanted - now).clamp(-step, step)
}

/// The cutscene's night fill over home (design 36), eased in and out; play
/// is left at none.
pub fn night_fill(
    intro: Res<IntroCutscene>,
    now: Res<super::intro::IntroNow>,
    settings: Res<pbd_app::config::LightingSettings>,
    time: Res<Time>,
) {
    let fill = settings.intro_night_fill;
    let at_far = now.0.is_some_and(|n| n.visit.is_some());
    let wanted = fill_wanted(intro.driving(), at_far, fill);
    let current = pbd_app::planet::intro_night_fill();
    if current == wanted {
        return;
    }
    let step = (fill - 1.0).abs().max(1e-3) / INTRO_FILL_EASE_S * time.delta_secs();
    pbd_app::planet::set_intro_night_fill(ease_fill(current, wanted, step));
}

/// The position readout (a developer's line) hidden while the cutscene
/// plays, and shown again after it (CLAUDE.md: a demo carries no debug
/// readout; the showcase's `hide_readout`).
pub fn hide_readout(
    intro: Res<IntroCutscene>,
    mut lines: Query<&mut Visibility, With<super::hud::NearFieldText>>,
    mut hid: Local<bool>,
) {
    let on = intro.driving();
    if on == *hid {
        return;
    }
    *hid = on;
    for mut v in &mut lines {
        *v = if on {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// The camp gone with the cutscene.
pub fn clear(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    camps: Query<Entity, With<IntroCamp>>,
    mut view: ResMut<pbd_app::field_light::SealedView>,
    env: Option<ResMut<pbd_app::audio::Environment>>,
) {
    if intro.voyage().is_some() {
        return;
    }
    for entity in &camps {
        commands.entity(entity).despawn();
    }
    if view.0 {
        view.0 = false;
    }
    if let Some(mut env) = env
        && env.sealed
    {
        env.sealed = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Design 36: the whole fill while the cutscene drives over home, none
    /// at a far world or in play; and it eases, never jumps.
    #[test]
    fn the_intro_fill_eases_and_play_has_none() {
        let fill = 4.0;
        assert_eq!(fill_wanted(true, false, fill), fill, "over home");
        assert_eq!(fill_wanted(true, true, fill), 1.0, "a far world");
        assert_eq!(fill_wanted(false, false, fill), 1.0, "play");
        // eased over INTRO_FILL_EASE_S at 60 fps, each frame a step at most
        let step = (fill - 1.0) / INTRO_FILL_EASE_S / 60.0;
        let mut g = 1.0;
        let mut frames = 0;
        while g != fill {
            let next = ease_fill(g, fill, step);
            assert!((next - g).abs() <= step + 1e-6);
            g = next;
            frames += 1;
        }
        assert!((88..=92).contains(&frames), "{frames}");
        assert_eq!(ease_fill(fill, 1.0, step), fill - step);
    }

    fn camp() -> Camp {
        let feet = DVec3::new(0.0, 4_860.0, 0.0);
        let x = DVec3::X;
        Camp::new(feet, x, feet + x * 0.9, -x)
    }

    /// The pit goes where the ground is flat round it, and stands on it.
    #[test]
    fn the_fire_pit_stands_on_flat_ground() {
        let c = camp();
        // a step of a metre over z < -1.5: the first spot's ring straddles it
        let ground = |p: DVec3| {
            let local = p - c.origin;
            if local.dot(c.z) < -1.5 { 1.0 } else { 0.0 }
        };
        let s = spots(&c, false, ground);
        assert_ne!((s.fire.x, s.fire.z), (FIRE_SPOTS[0].x, FIRE_SPOTS[0].z));
        assert_eq!(s.fire.y, ground(c.at(s.fire)));
        assert!(s.bedroll.is_some());
        // on flat ground, the first; a laid bedroll is the world's
        let s = spots(&c, true, |_| 0.0);
        assert_eq!(s.fire, FIRE_SPOTS[0]);
        assert!(s.bedroll.is_none());
    }

    /// The pit clears the bedroll and the sleeper.
    #[test]
    fn the_fire_pit_clears_the_bedroll() {
        for spot in FIRE_SPOTS {
            // the bedroll: 1.95 m along x round BEDROLL_AT, 0.78 m across
            let dx = (spot.x - BEDROLL_AT.x).abs() - 0.975;
            let dz = spot.z.abs() - 0.39;
            let gap = DVec3::new(dx.max(0.0), 0.0, dz.max(0.0)).length();
            assert!(gap > 0.8, "{spot}: {gap}");
        }
    }

    /// The fire burns through the night and is out aboard and after.
    #[test]
    fn the_fire_burns_through_the_night() {
        let (c, s) = (camp(), spots(&camp(), false, |_| 0.0));
        assert!(fire_light(&c, &s, 1.0).is_some());
        assert!(fire_light(&c, &s, shots::ABOARD_AT - 0.1).is_some());
        assert!(fire_light(&c, &s, shots::ABOARD_AT + 0.1).is_none());
        for t in [0.0, 3.3, 7.7] {
            assert!((0.84..=1.16).contains(&flicker(t)));
        }
    }

    /// The baked pit: each part one mesh, its normals unit and smooth (no
    /// face's corners disagree by more than a crease's turn on the stones),
    /// and nothing of it under the ground deeper than the stones' sunk feet.
    #[test]
    fn the_fire_pit_is_baked_whole() {
        let meshes = pbd_app::models::read_glb(FIRE_GLB).unwrap();
        let rows: Vec<PartRow> = ron::from_str(FIRE_RON).unwrap();
        assert_eq!(rows.len(), 4);
        for row in &rows {
            let m = meshes.iter().find(|m| m.name == row.model).unwrap();
            let mesh = m.to_mesh();
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("{} positions", row.model)
            };
            let low = p.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
            assert!(low > -0.1, "{}: {low}", row.model);
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("{} normals", row.model)
            };
            for v in n {
                let l = Vec3::from_array(*v).length();
                assert!((l - 1.0).abs() < 1e-3, "{}: {l}", row.model);
            }
        }
    }
}
