//! The far worlds in their own colours, turned as their ground is, and
//! giving way to the engine's planet in a fixed time (`intro-cutscene`
//! design 31).
//!
//! - **Dressed**: every far sphere the cutscene draws (each far world's,
//!   Tenebris's, and the catalog's Sequoia) wears its world's map baked from
//!   its generator ([`super::body_albedo`]), turned so its texels lie over
//!   the ground the engine's planet has there: the planet frame of the
//!   world's visit (`VisitFrame::turn`) carried into the frame the far
//!   things are drawn in (`Now::turn`).
//! - **Cross-faded** (owner, 2026-12-03: "make sure the fade in happens when
//!   you cross a threshold, fade ins have a fixed time, not distance based
//!   for graident"): when a visit begins, the far sphere's place is taken by
//!   [`FadeSphere`], the same map on the engine's planet a little over its
//!   ground, which leaves through the terrain's screen-door mask over the
//!   detail fade's time (`lod_fade_s`) of the cutscene's clock; the same
//!   time before the visit ends it comes back over the planet, and is whole
//!   when the far sphere takes its place again. Nothing is drawn
//!   half-faded by where the camera is, and the clock's hold holds it.

use bevy::prelude::*;

use super::body_albedo::{BodyAlbedos, FarBodyMaterial, far_body};
use super::intro::{IntroCutscene, IntroNow};
use super::intro_planet::LivePlanet;
use super::intro_worlds::{FarSphere, HomeSphere};
use super::scene::{Aubade, SystemBody};

/// The far sphere drawn over the engine's planet while one gives way to the
/// other.
#[derive(Component)]
pub struct FadeSphere {
    material: Handle<FarBodyMaterial>,
}

/// How far over the sea the fade sphere stands, m: over the summits, so the
/// planet under it is covered until the mask opens it.
const OVER_GROUND_M: f32 = 120.0;

/// The far sphere's share gone at voyage time `v`, with the visits' times
/// (`from`, `to`) and the fade's time: `Some((visit, share))` while one
/// gives way to the other, the share 0 whole to 1 gone. It begins as the
/// clock crosses the visit's start (leaving) and `fade_s` before its end
/// (coming back), runs for `fade_s` and is done: a moment in time, never a
/// place.
pub fn fade_at(visits: &[(f64, f64)], v: f64, fade_s: f64) -> Option<(usize, f64)> {
    let fade_s = fade_s.max(1e-3);
    visits.iter().enumerate().find_map(|(k, &(from, to))| {
        let span = (to - from).max(0.0);
        let fade = fade_s.min(0.5 * span);
        if v >= from && v < from + fade {
            Some((k, (v - from) / fade))
        } else if v >= to - fade && v < to {
            Some((k, (to - v) / fade))
        } else {
            None
        }
    })
}

/// MEASUREMENT (`intro-cutscene` design 58): `PBD_FAR_HOLD=<share>` holds
/// the fade sphere over the engine's planet at that share gone (0 whole, 1
/// gone) for the whole of every visit, so the far sphere and the terrain
/// can be shot from the same place at the same moment.
fn far_hold() -> Option<f64> {
    static ON: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("PBD_FAR_HOLD")
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(0.0, 1.0))
    })
}

/// The rotation that lays a map baked by `body_albedo` on Bevy's UV sphere
/// (its pole +Z) over the planet frame's ground (its pole +Y).
fn pole_up() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// Dress the far spheres in their baked maps, lit as the terrain is
/// (`far_body.wgsl`), as they are spawned: each far world's, and
/// Tenebris's in its own generator, the live one as the voyage starts.
#[allow(clippy::type_complexity)]
pub fn dress(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    mut albedos: ResMut<BodyAlbedos>,
    far: Query<(Entity, &FarSphere, &MeshMaterial3d<StandardMaterial>)>,
    home: Query<(Entity, &MeshMaterial3d<StandardMaterial>), With<HomeSphere>>,
    standard: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<FarBodyMaterial>>,
) {
    let Some(voyage) = intro.voyage() else {
        return;
    };
    let mut swap = |entity: Entity, from: &Handle<StandardMaterial>, generator: u32| {
        let Some(base) = standard.get(from) else {
            return;
        };
        let material = materials.add(far_body(base));
        albedos.wear(generator, material.id());
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(material));
    };
    for (entity, sphere, material) in &far {
        if let Some(l) = voyage.landings.get(sphere.0) {
            swap(entity, &material.0, l.generator);
        }
    }
    let generator = pbd_app::planet::generator_version();
    for (entity, material) in &home {
        swap(entity, &material.0, generator);
    }
    // The catalog's bodies with ground of their own are dressed by the sky
    // (`scene::setup`).
}

/// Turn the far spheres of the worlds visited so their maps lie over their
/// ground, after the cutscene places them.
#[allow(clippy::type_complexity)]
pub fn orient(
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    live: Option<Res<LivePlanet>>,
    aubade: Option<Res<Aubade>>,
    mut far: Query<(&FarSphere, &mut Transform), Without<SystemBody>>,
    mut bodies: Query<(&SystemBody, &mut Transform), Without<FarSphere>>,
) {
    let (Some(voyage), Some(now), Some(live)) = (
        intro.voyage().filter(|_| intro.driving()),
        now.0.as_ref(),
        live,
    ) else {
        return;
    };
    let turn_of = |k: usize| -> Option<Quat> {
        let frame = live.visit_frame(k)?;
        Some((now.turn * frame.turn.inverse()).as_quat() * pole_up())
    };
    for (sphere, mut t) in &mut far {
        if let Some(q) = turn_of(sphere.0) {
            t.rotation = q;
        }
    }
    let Some(aubade) = aubade else {
        return;
    };
    if !now.parked {
        return;
    }
    for (body, mut t) in &mut bodies {
        let Some(id) = aubade.0.bodies.get(body.0).map(|b| b.id.as_str()) else {
            continue;
        };
        if let Some(k) = voyage.landings.iter().position(|l| l.id == id)
            && let Some(q) = turn_of(k)
        {
            t.rotation = q;
        }
    }
}

/// The cross-fade: the fade sphere shown, placed and masked while a far
/// sphere and the engine's planet give way to each other.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn cross_fade(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    live: Option<Res<LivePlanet>>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    scatter: Option<Res<pbd_app::config::ScatterSettings>>,
    albedos: Res<BodyAlbedos>,
    mut spheres: Query<(&FadeSphere, &mut Transform, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FarBodyMaterial>>,
    mut seen: Local<Option<(usize, i8)>>,
) {
    let want = intro
        .voyage()
        .filter(|_| intro.driving())
        .zip(now.0.as_ref())
        .and_then(|(voyage, now)| {
            let (k, live) = (now.visit?, live.as_ref()?);
            let visits: Vec<(f64, f64)> = (0..voyage.landings.len())
                .map(|i| live.visit_frame(i).map_or((-1.0, -1.0), |f| (f.from, f.to)))
                .collect();
            let (at, share) = match far_hold() {
                Some(held) => (k, held),
                None => fade_at(
                    &visits,
                    now.v,
                    f64::from(scatter.as_ref().map_or(1.0, |s| s.lod_fade_s)),
                )?,
            };
            (at == k).then(|| {
                (
                    k,
                    share,
                    voyage.landings[k].generator,
                    voyage.landings[k].radius,
                )
            })
        });
    if spheres.is_empty() {
        let material = materials.add(far_body(&StandardMaterial::default()));
        commands.spawn((
            Name::new("Far world, fading"),
            FadeSphere {
                material: material.clone(),
            },
            Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(96, 48))),
            MeshMaterial3d(material),
            Transform::default(),
            Visibility::Hidden,
            bevy::camera::visibility::NoFrustumCulling,
            bevy::light::NotShadowCaster,
        ));
        return;
    }
    for (sphere, mut t, mut vis) in &mut spheres {
        let Some((k, share, generator, radius)) = want else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some(map) = albedos.get(generator) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if let Some(m) = materials.get_mut(&sphere.material) {
            if m.base.base_color_texture.as_ref() != Some(map) {
                m.base.base_color_texture = Some(map.clone());
            }
            m.extension.look.x = share as f32;
        }
        // On the engine's planet: its centre in render space, its pole the
        // planet frame's +Y.
        t.translation = render.center.as_vec3();
        t.rotation = pole_up();
        t.scale = Vec3::splat(radius as f32 + OVER_GROUND_M);
        vis.set_if_neq(Visibility::Inherited);
        let tenth = (share * 10.0).round() as i8;
        if *seen != Some((k, tenth)) {
            *seen = Some((k, tenth));
            info!(
                "INTRO_FAR_FADE t={:.2} world {k}: {:.0}% of the far sphere gone",
                intro.shown_t(),
                share * 100.0
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fade starts as the clock crosses the visit's start and runs for
    /// its fixed time; it comes back the same time before the end; between
    /// and outside, nothing is half-faded, wherever the camera is.
    #[test]
    fn the_fade_is_a_moment_in_time_not_a_place() {
        let visits = [(10.0, 30.0), (50.0, 51.0)];
        assert_eq!(fade_at(&visits, 9.99, 1.0), None);
        assert_eq!(fade_at(&visits, 10.0, 1.0), Some((0, 0.0)));
        let (_, mid) = fade_at(&visits, 10.5, 1.0).unwrap();
        assert!((mid - 0.5).abs() < 1e-9);
        assert_eq!(fade_at(&visits, 11.0, 1.0), None, "done after its time");
        assert_eq!(fade_at(&visits, 20.0, 1.0), None);
        let (_, back) = fade_at(&visits, 29.5, 1.0).unwrap();
        assert!((back - 0.5).abs() < 1e-9, "coming back: {back}");
        let (_, whole) = fade_at(&visits, 29.999, 1.0).unwrap();
        assert!(whole < 0.01, "whole as the visit ends");
        // a visit shorter than two fades splits its time between them
        let (_, short) = fade_at(&visits, 50.25, 1.0).unwrap();
        assert!((short - 0.5).abs() < 1e-9);
    }
}
