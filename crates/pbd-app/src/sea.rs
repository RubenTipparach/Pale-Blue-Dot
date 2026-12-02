//! The sea in the app: the one table (`pbd_core::sea`), built once from the
//! water settings and the planet's gravity; the sea state at a place, read off
//! the atmosphere; and what the water pass is handed each frame.
//!
//! The water shader draws the table with the sea state at the active camera,
//! and every hull floats on the same table with the state at the hull. Within
//! a view the two differ only by how much the weather changes over the
//! distance between them, which at the atmosphere's 181 m cells is little.

use crate::atmosphere::Air;
use crate::config::WaterSettings;
use crate::planet::terrain::{planet_radius, surface_height};
use bevy::{prelude::*, render::extract_resource::ExtractResource};
use pbd_core::sea::{SeaGpu, SeaState, SeaTable};
use std::sync::Arc;

/// The planet's surface gravity, m/s^2: the table's frequencies follow it.
pub fn surface_gravity() -> f32 {
    pbd_core::gravity::SURFACE_GRAVITY_MPS2_PER_G as f32
}

/// The sea's constants, shared by the drawing and every hull.
#[derive(Resource, Clone)]
pub struct Sea {
    pub table: Arc<SeaTable>,
    /// The radius of the mean sea surface, m.
    pub radius: f32,
    pub depth_offset_m: f32,
    /// `--gale <m/s>`, a capture instrument (`ocean-environments` 4.3,
    /// design B11): the wind the sea has caught up with, held at this over
    /// every direction, blowing along the atmosphere's own wind there (east
    /// where it is calm). `None` in play: the sea reads the atmosphere.
    pub gale_mps: Option<f32>,
}

impl Sea {
    pub fn new(water: &WaterSettings) -> Self {
        Self {
            table: Arc::new(SeaTable::new(water.sea, surface_gravity())),
            radius: planet_radius() - water.depth_offset_m,
            depth_offset_m: water.depth_offset_m,
            gale_mps: None,
        }
    }

    /// The sea state over a body-local direction: the wind the waves have
    /// caught up with and which way the wind blows there. Calm, with only the
    /// swell, when there is no atmosphere.
    pub fn state_at(&self, air: Option<&Air>, direction: Vec3) -> SeaState {
        if let Some(gale) = self.gale_mps {
            return self.table.state(gale, gale_wind(air, direction, gale));
        }
        match air {
            Some(air) => {
                let sample = air.now.sample(direction);
                self.table.state(sample.sea, sample.wind)
            }
            None => self.table.state(0.0, Vec3::ZERO),
        }
    }

    /// How deep the water is over a direction by the height field, m; zero on
    /// land. The column tier can say more; the waves only need the depth.
    pub fn depth_at(&self, direction: Vec3) -> f32 {
        (-surface_height(direction) - self.depth_offset_m).max(0.0)
    }
}

/// The wind of a forced gale over `direction` (`--gale`, an instrument):
/// `speed` along the atmosphere's wind there, or east where it is calm.
fn gale_wind(air: Option<&Air>, direction: Vec3, speed: f32) -> Vec3 {
    let along = air
        .map(|air| air.now.sample(direction).wind)
        .unwrap_or(Vec3::ZERO);
    let along = along - direction * along.dot(direction);
    let east = Vec3::Y.cross(direction).normalize_or(Vec3::X);
    along.normalize_or(east) * speed
}

/// What the water pass reads this frame: the table at the camera's sea state,
/// and how high the surface stands under the camera.
#[derive(Resource, Clone, ExtractResource)]
pub struct SeaNow {
    pub gpu: SeaGpu,
    /// The surface's height over the sea radius directly under the camera, m.
    pub camera_height: f32,
    /// The wind the sea has caught up with at the camera, m/s: what the
    /// spray and streaked foam start from (`ocean-environments` 4.3).
    pub wind_mps: f32,
    /// The turbidity of the water at the camera, per metre, eased
    /// (`pbd_core::ocean::Turbidity`; design B3). Negative until set.
    pub turbidity: f32,
}

impl Default for SeaNow {
    fn default() -> Self {
        Self {
            gpu: SeaGpu::default(),
            camera_height: 0.0,
            wind_mps: 0.0,
            turbidity: -1.0,
        }
    }
}

pub struct SeaPlugin;

impl Plugin for SeaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SeaNow>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
                SeaNow,
            >::default())
            .add_systems(PreStartup, init_sea)
            .add_systems(Startup, load_sea_module)
            .add_systems(
                PostUpdate,
                publish_sea
                    .after(bevy::transform::TransformSystems::Propagate)
                    .run_if(crate::world_open),
            );
    }
}

/// `shaders/sea.wgsl` is imported (`#import pbd::sea`) by the water pass, so
/// nothing loads it unless this does; held for the app's life.
#[derive(Resource)]
struct SeaModule(#[allow(dead_code)] Handle<Shader>);

fn load_sea_module(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(SeaModule(assets.load("shaders/sea.wgsl")));
}

/// `--gale <m/s>`: the capture instrument [`Sea::gale_mps`] is set from,
/// inserted by the launcher before startup. Nothing in play inserts it.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SeaGale(pub f32);

fn init_sea(mut commands: Commands, water: Res<WaterSettings>, gale: Option<Res<SeaGale>>) {
    let mut sea = Sea::new(&water);
    sea.gale_mps = gale.map(|g| g.0);
    commands.insert_resource(sea);
}

/// The sea state at the active camera, as the shader's table.
#[allow(clippy::too_many_arguments)]
fn publish_sea(
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Res<crate::planet::PlanetRenderFrame>,
    air: Option<Res<Air>>,
    sun: Res<crate::sky::Sun>,
    sea: Option<Res<Sea>>,
    water: Res<WaterSettings>,
    fauna: Option<Res<crate::config::FaunaConfig>>,
    time: Res<Time>,
    mut now: ResMut<SeaNow>,
) {
    let Some(sea) = sea else {
        return;
    };
    let camera = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| (transform.translation().as_dvec3() - frame.center).as_vec3())
        .unwrap_or(Vec3::Y * sea.radius);
    let direction = camera.normalize_or(Vec3::Y);
    let seconds = sun.clock.seconds;
    let state = sea.state_at(air.as_deref(), direction);
    let local = sea
        .table
        .local(&state, direction, sea.depth_at(direction), seconds);
    now.gpu = sea.table.gpu(&state, seconds);
    now.camera_height = local.height(camera, sea.radius);
    // The wind the sea has caught up with; from the shore, where the sea's
    // lane is zero, the surface wind blowing over it.
    now.wind_mps = sea.gale_mps.unwrap_or_else(|| {
        air.as_deref().map_or(0.0, |air| {
            let here = air.now.sample(direction);
            if here.sea > 0.0 {
                here.sea
            } else {
                here.wind.length()
            }
        })
    });
    // The water's turbidity under the eye, by its class and depth, eased so
    // a swim out or into a river mouth never steps.
    let limits = fauna.map_or_else(pbd_core::fauna::WaterLimits::default, |f| f.0.water);
    let depth = sea.depth_at(direction);
    let class =
        pbd_core::fauna::water_class(crate::planet::terrain_config(), direction, depth, &limits);
    let target = water
        .turbidity
        .at(class, depth, (limits.shallows_max_m, limits.shelf_max_m));
    now.turbidity = if now.turbidity < 0.0 {
        target
    } else {
        water
            .turbidity
            .ease(now.turbidity, target, time.delta_secs())
    };
}
