//! A shaft of light in the air drawn over the water (`intro-cutscene` design
//! 48): the saucer's beam, its cones and the pool where it lands, handed to
//! the water's sheet so the sea does not cover it.
//!
//! The beam is drawn additive in the main pass (`beam.wgsl`) and writes no
//! depth. The water is composed after the main pass (`planet_water`): where
//! it lies over the sea floor it replaces the scene's colour with its own,
//! taking the scene only as the refracted, absorbed view through it, so the
//! light in the air over the water was lost. With this, the sheet takes the
//! beam's light out of what it sees through itself and lays the light in the
//! air between the eye and the surface, and the pool's glow on the surface,
//! over itself whole, from the same maths (`shaders/beam_light.wgsl`, which
//! both shaders import). The pattern is the held glow's
//! (`carried_light::HeldGlow`).
//!
//! Written by whoever draws a beam (the intro cutscene) after the transforms
//! are propagated; zero, and nothing evaluated per pixel, otherwise.

use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;

/// One cone of a shaft, render space.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct ShaftCone {
    /// The well's end of the axis (the source) and the ground's.
    pub top: Vec3,
    pub bottom: Vec3,
    /// The radius at each end, m.
    pub top_r: f32,
    pub foot_r: f32,
    /// `beam.wgsl`'s look: x brightness (zero: not drawn), z the edge's
    /// softness, w the dust in it.
    pub look: Vec4,
}

/// The shaft drawn this frame, render space; `Default` draws none.
#[derive(Resource, Clone, Copy, Default, Debug, PartialEq, ExtractResource)]
pub struct LightShaft {
    /// The core and its halo.
    pub cones: [ShaftCone; 2],
    /// The light at the well and at the ground, linear.
    pub top_rgb: Vec3,
    pub foot_rgb: Vec3,
    /// The pool on the ground: its centre, its plane's normal, its radius m
    /// and its brightness (zero: none).
    pub pool_centre: Vec3,
    pub pool_normal: Vec3,
    pub pool_radius: f32,
    pub pool_bright: f32,
}

/// The water's lanes for the shaft (`water.wgsl`'s `beam_*`), with the
/// positions moved into the body frame the water draws in: `center` is the
/// planet's centre in render space, subtracted in f64 as the camera is
/// (`PlanetRenderFrame::camera_and_clip`). `time` is the clock the motes rise
/// on (the main pass's `globals.time`), `pix_at_1m` one pixel's width in m at
/// a metre.
pub fn lanes(
    shaft: &LightShaft,
    center: bevy::math::DVec3,
    time: f32,
    pix_at_1m: f32,
) -> [Vec4; 10] {
    if !shaft.drawn() {
        return [Vec4::ZERO; 10];
    }
    let body = |p: Vec3| (p.as_dvec3() - center).as_vec3();
    let cone = |c: &ShaftCone| {
        [
            body(c.top).extend(c.top_r),
            body(c.bottom).extend(c.foot_r),
            c.look,
        ]
    };
    let [a0, a1, a2] = cone(&shaft.cones[0]);
    let [b0, b1, b2] = cone(&shaft.cones[1]);
    [
        a0,
        a1,
        a2,
        b0,
        b1,
        b2,
        shaft.top_rgb.extend(time),
        shaft.foot_rgb.extend(pix_at_1m),
        body(shaft.pool_centre).extend(shaft.pool_radius),
        shaft
            .pool_normal
            .normalize_or_zero()
            .extend(shaft.pool_bright),
    ]
}

impl LightShaft {
    /// Whether any of it is drawn.
    pub fn drawn(&self) -> bool {
        self.cones.iter().any(|c| c.look.x > 0.0) || self.pool_bright > 0.0
    }
}

pub struct LightShaftPlugin;

impl Plugin for LightShaftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightShaft>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
                LightShaft,
            >::default())
            .add_systems(Startup, load_beam_module);
    }
}

/// `shaders/beam_light.wgsl` is imported (`#import pbd::beam`) by the beam's
/// material and the water, so nothing loads it unless this does; held for
/// the app's life.
#[derive(Resource)]
struct BeamModule(#[allow(dead_code)] Handle<bevy::shader::Shader>);

fn load_beam_module(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(BeamModule(assets.load("shaders/beam_light.wgsl")));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::DVec3;

    #[test]
    fn no_shaft_hands_the_water_nothing() {
        assert!(!LightShaft::default().drawn());
        assert_eq!(
            lanes(
                &LightShaft::default(),
                DVec3::new(1e6, 0.0, 0.0),
                3.0,
                0.001
            ),
            [Vec4::ZERO; 10]
        );
    }

    /// The positions go to the body frame as the camera does (render space
    /// less the planet's centre, in f64), the radii and looks unchanged.
    #[test]
    fn the_lanes_are_in_the_body_frame() {
        let shaft = LightShaft {
            cones: [
                ShaftCone {
                    top: Vec3::new(10.0, 20.0, 30.0),
                    bottom: Vec3::new(10.0, 5.0, 30.0),
                    top_r: 1.1,
                    foot_r: 3.0,
                    look: Vec4::new(0.12, 0.0, 1.6, 1.0),
                },
                ShaftCone::default(),
            ],
            top_rgb: Vec3::ONE,
            foot_rgb: Vec3::X,
            pool_centre: Vec3::new(10.0, 5.15, 30.0),
            pool_normal: Vec3::Y * 2.0,
            pool_radius: 6.6,
            pool_bright: 0.2,
        };
        let center = DVec3::new(0.0, -4800.0, 0.0);
        let l = lanes(&shaft, center, 7.5, 0.002);
        assert_eq!(l[0], Vec4::new(10.0, 4820.0, 30.0, 1.1));
        assert_eq!(l[1], Vec4::new(10.0, 4805.0, 30.0, 3.0));
        assert_eq!(l[2], shaft.cones[0].look);
        assert_eq!(l[5].x, 0.0, "the halo off");
        assert_eq!(l[6].w, 7.5);
        assert_eq!(l[7].w, 0.002);
        assert_eq!(l[8], Vec4::new(10.0, 4805.15, 30.0, 6.6));
        assert_eq!(l[9], Vec4::new(0.0, 1.0, 0.0, 0.2));
    }
}
