//! The moons' light in the game (`moonlight`; the owner, 2026-12-03:
//! "tenebris should have a moon, moon light?", "it just seems kinda flat
//! shaded at night").
//!
//! Once a frame, from where the camera is, [`follow_the_moons`] asks
//! `pbd_core::moonlight` where each moon of Tenebris stands and how bright it
//! is, and keeps the result in [`Moonlight`]: two directional lights (the
//! shadow caster's candidate first) that the terrain's shader and
//! `field_lit.wgsl` add beside the sun, and whether the first casts through
//! the sun's cascades tonight (design 4). The camera's place is taken
//! body-relative in f64 (`camera - frame.center`, as the cascades' fit takes
//! it); only unit directions are cast to f32.

use crate::config::LightingSettings;
use crate::planet::PlanetRenderFrame;
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};

/// One moon's light this frame, in the planet's frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beam {
    /// The way to the moon from the camera, unit.
    pub direction: Vec3,
    /// What it gives a face turned to it, in the shaders' units (the noon
    /// sun about one), after the night's share and the air; zero: none.
    pub rgb: Vec3,
    /// Its apparent radius as a tangent: how soft its shadows are.
    pub spread: f32,
}

/// The moons' light this frame (design 1 to 4).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, ExtractResource)]
pub struct Moonlight {
    /// The caster's candidate (the brighter), then the other.
    pub beams: [Beam; 2],
    /// Whether the first casts through the sun's cascades: one caster at a
    /// time, the sun's when false.
    pub casts: bool,
    /// The catalog index of the moon that cast last frame (its hysteresis).
    caster: Option<usize>,
}

impl Moonlight {
    /// The way the cascades are fitted toward: the casting moon's, or the
    /// sun's.
    pub fn shadow_toward(&self, sun: Vec3) -> Vec3 {
        if self.casts {
            self.beams[0].direction
        } else {
            sun
        }
    }

    /// As the shaders read it: the first moon's way (w one while it casts),
    /// its light (w its spread), then the second's.
    pub fn packed(&self) -> [Vec4; 4] {
        let [a, b] = self.beams;
        [
            a.direction.extend(if self.casts { 1.0 } else { 0.0 }),
            a.rgb.extend(a.spread),
            b.direction.extend(0.0),
            b.rgb.extend(b.spread),
        ]
    }

    /// The light the moons give a face turned `up` (the meter's ground).
    pub fn on(&self, up: Vec3) -> Vec3 {
        self.beams
            .iter()
            .map(|b| b.rgb * b.direction.dot(up).max(0.0))
            .sum()
    }
}

/// The moons light only Tenebris: no other world's ground is drawn, by its
/// size and its own sheets.
fn on_home() -> bool {
    (crate::planet::planet_radius() - crate::planet::TENEBRIS_RADIUS).abs() < 1.0
        && !crate::planet::terrain::sheets_overridden()
}

/// Rec. 709 luminance.
fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// Light the night from the moons, from where the active camera is.
pub fn follow_the_moons(
    sun: Option<Res<crate::sky::Sun>>,
    frame: Option<Res<PlanetRenderFrame>>,
    settings: Res<LightingSettings>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut moonlight: ResMut<Moonlight>,
) {
    let (Some(sun), Some(frame)) = (sun, frame) else {
        return;
    };
    let Some(eye) = cameras
        .iter()
        .find(|(camera, _)| camera.is_active)
        .map(|(_, t)| t.translation().as_dvec3())
    else {
        return;
    };
    *moonlight = moonlight_at(
        &settings,
        sun.clock,
        frame.center,
        eye,
        on_home(),
        moonlight.caster,
    );
    // A measurement instrument, with the eye's (`PBD_EV_LOG`): the moons
    // each frame.
    if std::env::var_os("PBD_EV_LOG").is_some() {
        let up = (eye - frame.center)
            .normalize_or(bevy::math::DVec3::Y)
            .as_vec3();
        let [a, b] = moonlight.beams;
        info!(
            "MOON casts={} first el={:.3} rgb={:.4},{:.4},{:.4} second el={:.3} luma={:.4}",
            moonlight.casts,
            a.direction.dot(up),
            a.rgb.x,
            a.rgb.y,
            a.rgb.z,
            b.direction.dot(up),
            luma(b.rgb)
        );
    }
}

/// The moons' light seen from `eye`, with the planet's centre at `centre`
/// (both in one frame, f64), at `clock`; `was` the moon that cast last
/// frame. None off Tenebris.
pub fn moonlight_at(
    settings: &LightingSettings,
    clock: pbd_core::daylight::Clock,
    centre: bevy::math::DVec3,
    eye: bevy::math::DVec3,
    home: bool,
    was: Option<usize>,
) -> Moonlight {
    use std::sync::OnceLock;
    static SYSTEM: OnceLock<pbd_core::system::System> = OnceLock::new();
    if !home || settings.moon_light <= 0.0 {
        return Moonlight::default();
    }
    let system = SYSTEM.get_or_init(pbd_core::system::System::shipped);
    let radius = f64::from(crate::planet::TENEBRIS_RADIUS);
    let up = (eye - centre).normalize_or(bevy::math::DVec3::Y).as_vec3();
    let night = pbd_core::moonlight::night_share(clock.elevation(up));
    let moons = pbd_core::moonlight::moons_seen(system, clock, centre, eye, radius);
    let beams: Vec<(usize, Beam)> = moons
        .iter()
        .map(|m| {
            let rgb = pbd_core::moonlight::moon_rgb(
                m.elevation as f32,
                (m.strength as f32) * night,
                settings.moon_light,
                settings.moon_tint,
            );
            (
                m.index,
                Beam {
                    direction: m.direction.as_vec3(),
                    rgb: Vec3::from_array(rgb),
                    spread: m.angular_radius.tan() as f32,
                },
            )
        })
        .collect();
    let light: Vec<f32> = beams.iter().map(|(_, b)| luma(b.rgb)).collect();
    let was_at = was.and_then(|w| beams.iter().position(|(i, _)| *i == w));
    let cast = pbd_core::moonlight::caster(&light, was_at);
    // the caster's candidate first: the one that casts, else the brighter
    let first = cast.unwrap_or_else(|| {
        light
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i)
    });
    let mut out = Moonlight {
        casts: cast.is_some(),
        caster: cast.map(|c| beams[c].0),
        ..default()
    };
    if let Some((_, b)) = beams.get(first) {
        out.beams[0] = *b;
    }
    if let Some((_, b)) = beams
        .iter()
        .enumerate()
        .find(|(i, _)| *i != first)
        .map(|(_, b)| b)
    {
        out.beams[1] = *b;
    }
    out
}

/// The moons' light, each frame before the cascades are fitted.
pub struct MoonlightPlugin;

impl Plugin for MoonlightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Moonlight>()
            .add_plugins(ExtractResourcePlugin::<Moonlight>::default())
            .add_systems(
                PostUpdate,
                follow_the_moons
                    .after(TransformSystems::Propagate)
                    .before(crate::planet::shadow::fit_cascades)
                    .run_if(crate::world_open),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec3;
    use pbd_core::daylight::Clock;

    fn at(day: u32, hour: f32, centre: DVec3, lat_lon: (f32, f32)) -> Moonlight {
        let up = pbd_core::geo::direction(pbd_core::geo::LatLon {
            lat: lat_lon.0.to_radians(),
            lon: lat_lon.1.to_radians(),
        });
        let eye = centre + up.as_dvec3() * f64::from(crate::planet::TENEBRIS_RADIUS + 80.0);
        moonlight_at(
            &LightingSettings::default(),
            Clock::at(day, hour),
            centre,
            eye,
            true,
            None,
        )
    }

    const HOLBROOK: (f32, f32) = (29.69673, 1.19287);

    /// Day 8 at 04:00 over Holbrook: Lantern near full, high; it lights and
    /// casts. Noon the same day: nothing, and the sun keeps the cascades.
    #[test]
    fn a_full_lantern_casts_at_night_and_nothing_by_day() {
        let night = at(8, 4.0, DVec3::ZERO, HOLBROOK);
        assert!(night.casts, "{night:?}");
        assert!(luma(night.beams[0].rgb) > 0.02, "{night:?}");
        let sun = Vec3::X;
        assert_eq!(night.shadow_toward(sun), night.beams[0].direction);
        let noon = at(8, 13.0, DVec3::ZERO, HOLBROOK);
        assert!(!noon.casts);
        assert_eq!(noon.beams[0].rgb, Vec3::ZERO);
        assert_eq!(noon.beams[1].rgb, Vec3::ZERO);
        assert_eq!(noon.shadow_toward(sun), sun);
        // the packing: the caster flag rides with the first moon
        assert_eq!(night.packed()[0].w, 1.0);
        assert_eq!(noon.packed()[0].w, 0.0);
    }

    /// Both moons under the horizon (day 5, 01:00 over Holbrook): no light,
    /// no caster.
    #[test]
    fn a_moonless_night_has_no_moonlight() {
        let dark = at(5, 1.0, DVec3::ZERO, HOLBROOK);
        assert!(!dark.casts);
        assert!(
            luma(dark.beams[0].rgb) < 1e-4 && luma(dark.beams[1].rgb) < 1e-4,
            "{dark:?}"
        );
    }

    /// The same night with the planet far from the render origin: the same
    /// moons, the same light.
    #[test]
    fn an_offset_planet_has_the_same_moonlight() {
        let here = at(8, 4.0, DVec3::ZERO, HOLBROOK);
        let there = at(8, 4.0, DVec3::new(2.0e9, -5.0e8, 1.0e7), HOLBROOK);
        assert_eq!(here.casts, there.casts);
        for (a, b) in here.beams.iter().zip(&there.beams) {
            assert!(a.direction.distance(b.direction) < 1e-5);
            assert!(a.rgb.distance(b.rgb) < 1e-6);
        }
    }

    /// Off Tenebris the moons light nothing.
    #[test]
    fn another_world_has_no_moonlight() {
        let clock = Clock::at(8, 4.0);
        let m = moonlight_at(
            &LightingSettings::default(),
            clock,
            DVec3::ZERO,
            DVec3::Y * 5000.0,
            false,
            None,
        );
        assert_eq!(m, Moonlight::default());
    }
}
