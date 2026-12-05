//! MEASUREMENT (`intro-cutscene` design 53): `PBD_INTRO_TRACE=1` logs one
//! `INTRO_TRACE` line a frame while the cutscene drives, after the transforms
//! are propagated: the stars' error on screen (how far a star stands from
//! where the camera's frame turn alone would put it; before design 53 the
//! field's 180 km shell stood up to 8 km off the eye, and this read its
//! parallax), and
//! everything that lights the saucer (which copy is shown, the key light's
//! direction, colour and lux, the exposure, the far copy's colour, the hull
//! lamp, the near copy's sun share) with the saucer's place and size on the
//! screen, so a take's frames can be measured in its box. Changes nothing
//! drawn.

use bevy::prelude::*;

/// Whether the trace is on (read once).
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PBD_INTRO_TRACE").is_ok_and(|v| v.trim() == "1"))
}

/// Test directions in the system frame, as the star mesh's local places
/// are (`scene`'s field, turned by its transform's rotation).
const PROBES: [Vec3; 4] = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.6, -0.48, 0.64)];

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn trace(
    intro: Res<super::intro::IntroCutscene>,
    now: Res<super::intro::IntroNow>,
    cameras: Query<(&Camera, &GlobalTransform, Option<&bevy::camera::Exposure>), With<Camera3d>>,
    stars: Query<&GlobalTransform, With<super::scene::Stars>>,
    saucers: Query<&GlobalTransform, With<super::intro::IntroSaucer>>,
    near: Query<
        (&InheritedVisibility, Option<&pbd_app::field_light::SunSeen>),
        With<super::intro_models::SaucerNear>,
    >,
    parts: Query<
        (
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&MeshMaterial3d<pbd_app::field_light::FieldLitMaterial>>,
        ),
        With<super::intro_models::SaucerPart>,
    >,
    lamps: Query<&PointLight, With<super::intro_models::HullLamp>>,
    (cross, far_shown): (
        Query<&pbd_app::field_light::CrossFaded, With<super::intro_models::SaucerPart>>,
        Query<&InheritedVisibility, With<super::intro_models::SaucerFar>>,
    ),
    key: Query<(&DirectionalLight, &GlobalTransform), With<super::scene::SunLight>>,
    (materials, lit_materials): (
        Res<Assets<StandardMaterial>>,
        Res<Assets<pbd_app::field_light::FieldLitMaterial>>,
    ),
) {
    if !on() || !intro.driving() {
        return;
    }
    let Some((camera, eye, exposure)) = cameras.iter().find(|(c, _, _)| c.is_active) else {
        return;
    };
    let t = intro.shown_t();
    let now = now.0.as_ref();
    // The stars (`stars.wgsl` draws each at infinity, its direction turned by
    // the field's rotation alone): each probe's direction as drawn, against
    // the direction the camera's frame turn gives it in the system frame.
    let turn = now.map_or(Quat::IDENTITY, |n| n.turn.as_quat());
    let mut err = 0.0_f32;
    if let Some(field) = stars.iter().next() {
        for s in PROBES {
            let drawn = field.rotation() * s.normalize();
            err = err.max(drawn.angle_between(turn * s.normalize()).to_degrees());
        }
    }
    let field_rot = stars.iter().next().map_or(Quat::IDENTITY, |f| f.rotation());
    // the field's turn against the camera's frame turn (the cutscene's)
    let field_vs_turn = field_rot.angle_between(turn).to_degrees();
    // The saucer.
    let (sx, sy, spx) = saucers
        .iter()
        .next()
        .and_then(|s| {
            let at = s.translation();
            let c = camera.world_to_viewport(eye, at).ok()?;
            let edge = camera.world_to_viewport(eye, at + eye.right() * 9.0).ok()?;
            Some((c.x, c.y, c.distance(edge)))
        })
        .unwrap_or((-1.0, -1.0, 0.0));
    let (near_on, seen) = near
        .iter()
        .next()
        .map_or((false, None), |(v, s)| (v.get(), s.map(|s| s.sun)));
    let k = parts
        .iter()
        .next()
        .and_then(|(standard, lit)| {
            lit.and_then(|m| lit_materials.get(&m.0).map(|m| &m.base))
                .or_else(|| standard.and_then(|m| materials.get(&m.0)))
        })
        .map_or(Vec3::ZERO, |m| {
            let c = m.base_color.to_linear();
            Vec3::new(c.red, c.green, c.blue)
        });
    let lamp = lamps.iter().next().map_or(0.0, |l| l.intensity);
    let (lux, col, dir) = key
        .iter()
        .next()
        .map_or((0.0, Vec3::ZERO, Vec3::ZERO), |(l, g)| {
            let c = l.color.to_linear();
            (
                l.illuminance,
                Vec3::new(c.red, c.green, c.blue),
                -g.forward().as_vec3(),
            )
        });
    // the key light toward the camera from the saucer: + lights the side seen
    let facing = saucers.iter().next().map_or(0.0, |s| {
        dir.dot((eye.translation() - s.translation()).normalize_or_zero())
    });
    // the key light's direction in the system frame (turned back)
    let dir_sys = turn.inverse() * dir;
    let ex = exposure.copied().unwrap_or_default().exposure();
    info!(
        "INTRO_TRACE t={t:.3} visit={:?} parked={} near={near_on} far={} cross={:?} seen={} k=({:.4},{:.4},{:.4}) lux={lux:.0} col=({:.3},{:.3},{:.3}) dir_sys=({:.3},{:.3},{:.3}) facing={facing:.3} lamp={lamp:.0} ex={ex:.4} saucer=({sx:.0},{sy:.0},{spx:.1}) star_err={err:.4} field_vs_turn={field_vs_turn:.3}",
        now.and_then(|n| n.visit),
        now.is_some_and(|n| n.parked),
        far_shown.iter().next().is_some_and(|v| v.get()),
        cross.iter().next(),
        seen.map_or("-".to_string(), |s| format!(
            "({:.3},{:.3},{:.3})",
            s.x, s.y, s.z
        )),
        k.x,
        k.y,
        k.z,
        col.x,
        col.y,
        col.z,
        dir_sys.x,
        dir_sys.y,
        dir_sys.z,
    );
}

/// MEASUREMENT (`intro-cutscene` design 55): with `PBD_INTRO_TRACE=1`, one
/// `INTRO_VORTEX` line every fifth of a second in the vortex: whether the
/// view is sealed, the world's lights that could reach the flyers (the key
/// light's lux and its direction in the tunnel's frame; Bevy's ambient) and
/// the exposure; and each flyer's era and place in the tunnel with its warp
/// lights (the core's key and the streaks' fill: colour times power, how far
/// and whether it faces the eye). `PBD_VORTEX_OFF=<terms>` (any of `sun`,
/// `ambient`, comma-separated) takes those terms away while the vortex
/// plays, so a still can be shot one term off. Changes nothing drawn unless
/// that is set.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn trace_vortex(
    intro: Res<super::intro::IntroCutscene>,
    cameras: Query<(&Camera, &GlobalTransform, Option<&bevy::camera::Exposure>), With<Camera3d>>,
    roots: Query<&GlobalTransform, With<super::intro::IntroVortex>>,
    flyers: Query<(
        Entity,
        &super::intro_vortex::Flyer,
        &GlobalTransform,
        &InheritedVisibility,
    )>,
    parts: Query<(
        &super::intro_vortex::FlyerPart,
        &pbd_app::field_light::LightRows,
    )>,
    mut key: Query<(&mut DirectionalLight, &GlobalTransform), With<super::scene::SunLight>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    sealed: Res<pbd_app::field_light::SealedView>,
    frame: Res<pbd_app::planet::PlanetRenderFrame>,
    mut last: Local<f64>,
) {
    let Some(super::intro_shots::After::Vortex { era, t, .. }) =
        intro.after_shot().filter(|_| intro.driving())
    else {
        return;
    };
    // the terms taken away for a one-term-off still
    let off = std::env::var("PBD_VORTEX_OFF").unwrap_or_default();
    let off = |term: &str| off.split(',').any(|s| s.trim() == term);
    if off("sun") {
        for (mut l, _) in &mut key {
            l.illuminance = 0.0;
        }
    }
    if off("ambient") {
        ambient.brightness = 0.0;
    }
    if !on() || (t - *last).abs() < 0.2 {
        return;
    }
    *last = t;
    let (Some((_, eye, exposure)), Some(root)) = (
        cameras.iter().find(|(c, _, _)| c.is_active),
        roots.iter().next(),
    ) else {
        return;
    };
    let ex = exposure.copied().unwrap_or_default().exposure();
    let turn = root.compute_transform().rotation;
    let (lux, sun_world) = key.iter().next().map_or((0.0, Vec3::ZERO), |(l, g)| {
        (l.illuminance, -g.forward().as_vec3())
    });
    let sun_dir = turn.inverse() * sun_world;
    let a = ambient.color.to_linear();
    info!(
        "INTRO_VORTEX t={t:.2} era={era} sealed={} ex={ex:.5} sun_lux={lux:.0} sun_dir_tunnel=({:.2},{:.2},{:.2}) ambient={:.1}x({:.3},{:.3},{:.3})",
        sealed.0, sun_dir.x, sun_dir.y, sun_dir.z, ambient.brightness, a.red, a.green, a.blue
    );
    // the rows are in the planet's frame: the render frame's centre added back
    let centre = frame.center.as_vec3();
    for (entity, f, at, shown) in &flyers {
        if !shown.get() {
            continue;
        }
        let p = at.translation();
        let local = turn.inverse() * (p - root.translation());
        let to_eye = (eye.translation() - p).normalize_or_zero();
        info!(
            "INTRO_VORTEX_FLYER era={} k={} size={:.1} at=({:.1},{:.1},{:.1}) eye_d={:.1}",
            f.era,
            f.k,
            f.size,
            local.x,
            local.y,
            local.z,
            eye.translation().distance(p),
        );
        let Some((_, rows)) = parts.iter().find(|(part, _)| part.0 == entity) else {
            continue;
        };
        for (k, row) in rows.0.iter().enumerate() {
            let light = row.at.truncate() + centre;
            let d = light.distance(p);
            let faces = (light - p).normalize_or_zero().dot(to_eye);
            let c = row.colour;
            info!(
                "INTRO_VORTEX_LIGHT era={} k={} light={k} rgb=({:.3},{:.3},{:.3}) d={d:.1} toward_eye={faces:.2}",
                f.era, f.k, c.x, c.y, c.z
            );
        }
    }
}
