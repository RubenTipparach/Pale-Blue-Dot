//! Bevy + Avian simulation shared by the desktop explorer and headless checks.
//! `PaleBlueDotPlugin` submits accelerations; Avian alone integrates ship pose.

#[cfg(feature = "desktop")]
pub mod atmosphere;
#[cfg(feature = "desktop")]
pub mod audio;
#[cfg(feature = "desktop")]
pub mod automation;
#[cfg(feature = "desktop")]
pub mod beaver;
#[cfg(feature = "desktop")]
pub mod bloom;
pub mod build_view;
pub mod builds;
#[cfg(feature = "desktop")]
pub mod carried_light;
pub mod character;
pub mod chests;
pub mod clutter;
#[cfg(feature = "desktop")]
pub mod coast_walk;
pub mod combat;
#[cfg(feature = "desktop")]
pub mod compass;
#[cfg(feature = "desktop")]
pub mod config;
pub mod construction;
#[cfg(feature = "desktop")]
pub mod controls;
#[cfg(feature = "desktop")]
pub mod critters;
pub mod debug_mode;
pub mod dock;
#[cfg(feature = "desktop")]
pub mod drops;
#[cfg(feature = "desktop")]
pub mod economy;
pub mod field_light;
#[cfg(feature = "desktop")]
pub mod fish;
#[cfg(feature = "desktop")]
pub mod flight_view;
#[cfg(feature = "desktop")]
pub mod held;
#[cfg(feature = "desktop")]
pub mod hotbar;
#[cfg(feature = "desktop")]
pub mod husbandry;
#[cfg(feature = "desktop")]
pub mod interact;
#[cfg(feature = "desktop")]
pub mod kitchen;
pub mod light_shaft;
#[cfg(feature = "desktop")]
pub mod loading;
#[cfg(feature = "desktop")]
pub mod locale;
pub mod logs;
#[cfg(feature = "desktop")]
pub mod memory_trace;
#[cfg(feature = "desktop")]
pub mod mips;
#[cfg(feature = "desktop")]
pub mod missions;
#[cfg(feature = "desktop")]
pub mod models;
pub mod moonlight;
#[cfg(feature = "desktop")]
pub mod motion_trace;
pub mod net_play;
pub mod sim_origin;
pub mod step_trace;
pub use sim_origin::SimSpace;
pub mod ecumenopolis;
#[cfg(feature = "desktop")]
pub mod hangar_bench;
#[cfg(feature = "desktop")]
pub mod night_lights;
#[cfg(feature = "desktop")]
pub mod overlay;
pub mod paths;
#[cfg(feature = "desktop")]
pub mod place;
#[cfg(feature = "desktop")]
pub mod planet;
#[cfg(feature = "desktop")]
pub mod power;
pub mod rail;
#[cfg(feature = "desktop")]
pub mod render_origin;
pub mod repro;
pub mod river_band;
pub mod river_fill;
pub mod river_walk;
pub mod roads;
#[cfg(feature = "desktop")]
pub mod ruins;
#[cfg(feature = "desktop")]
pub mod saves;
#[cfg(feature = "desktop")]
pub mod sea;
#[cfg(feature = "desktop")]
pub mod settings;
pub mod ships;
#[cfg(feature = "desktop")]
pub mod sites;
#[cfg(feature = "desktop")]
pub mod sky;
// Survival in the game (`survival-mode` tasks 4.1, 4.2, 4.8, 4.9, 6.6).
#[cfg(feature = "desktop")]
pub mod infra_missions;
#[cfg(feature = "desktop")]
pub mod survival;
#[cfg(feature = "desktop")]
pub mod tone;
#[cfg(feature = "desktop")]
pub mod town_growth;
pub mod town_missions;
pub mod towns;
pub mod townsfolk;
pub mod traffic;
#[cfg(feature = "desktop")]
pub mod tree_fx;
pub mod tree_shake;
pub mod trees_taken;
#[cfg(feature = "desktop")]
pub mod ui_kit;
pub mod ui_park;
#[cfg(feature = "desktop")]
pub mod vehicles;
#[cfg(feature = "desktop")]
pub mod walking;
pub mod water_flow;
#[cfg(feature = "desktop")]
pub mod weapon_models;
#[cfg(feature = "desktop")]
pub mod weather;
// Fire in a Survival world (`wildfire` tasks 4.1 to 4.4).
#[cfg(feature = "desktop")]
pub mod wildfire;
pub mod world_map;
pub mod yard_props;

#[cfg(all(test, feature = "desktop"))]
mod clutter_gpu_tests;
#[cfg(all(test, feature = "desktop"))]
mod lens_gpu_tests;
#[cfg(all(test, feature = "desktop"))]
mod map_gpu_tests;
#[cfg(all(test, feature = "desktop"))]
mod sea_gpu_tests;
#[cfg(test)]
mod shader_tests;
#[cfg(all(test, feature = "desktop"))]
mod stars_gpu_tests;
#[cfg(all(test, feature = "desktop"))]
mod weather_gpu_tests;

use std::time::Duration;

use avian3d::prelude::*;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use pbd_core::{
    DQuat, DVec3,
    flight::{FlightAcceleration, FlightInput, FlightLimits, FlightMotion, control_acceleration},
    frame::{KinematicState, LocalFrame},
    gravity::{GravityQuery, GravityWell, anchor_gravity_at},
    orbit::{CircularOrbit, Ephemeris, RailsBody, RailsBodyKind},
};

pub const FIXED_HZ: f64 = 60.0;
/// Absolute impact/emergency envelope; mode speed targets live in FlightLimits.
pub const SAFETY_SPEED: f32 = 600.0;
pub const SAFETY_ANGULAR_SPEED: f32 = 1.5;

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SimulationClock {
    pub ticks: u64,
    pub seconds: f64,
}

/// Present while the loading screen prepares the world (`loading-screen`
/// decision 2): `Startup` has not run, so nothing the planet makes exists
/// yet. Absent in every app without the screen.
#[derive(Resource, Default)]
pub struct WorldLoading {
    /// The world is prepared: the next frame opens it.
    pub open_next: bool,
}

/// Whether the world is open: the condition for a game system in a schedule
/// the loading screen runs (`PostUpdate`, `Last`) that needs what `Startup`
/// makes.
pub fn world_open(loading: Option<Res<WorldLoading>>) -> bool {
    loading.is_none()
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct PhysicsFrame(pub LocalFrame);

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ShipController {
    pub limits: FlightLimits,
    pub input: FlightInput,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct GlobalShipState(pub KinematicState);

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct LastFlightCommand(pub FlightAcceleration);

#[derive(Resource, Clone, Debug)]
pub struct CelestialScene {
    pub ephemeris: Ephemeris,
    pub states: Vec<KinematicState>,
    /// Body IDs index the ephemeris; centres are sampled from its current states.
    pub gravity: Vec<GravityWell>,
}

impl CelestialScene {
    /// A stationary planet with gravity expressed in Tenebris g (25 m/s²).
    pub fn planet_at_origin(radius: f64, gravity_g: f64) -> Self {
        let ephemeris = Ephemeris::new(vec![RailsBody {
            kind: RailsBodyKind::Planet,
            parent: None,
            orbit: CircularOrbit::stationary(),
        }])
        .unwrap();
        let states = ephemeris.sample(0.0);
        Self {
            ephemeris,
            states,
            gravity: vec![GravityWell::new(0, DVec3::ZERO, radius, gravity_g)],
        }
    }

    pub fn vacuum() -> Self {
        Self {
            ephemeris: Ephemeris::new(vec![]).unwrap(),
            states: vec![],
            gravity: vec![],
        }
    }

    pub fn demo() -> Self {
        let orbit =
            |radius, period| CircularOrbit::new(radius, period, 0.0, DQuat::IDENTITY).unwrap();
        let ephemeris = Ephemeris::new(vec![
            RailsBody {
                kind: RailsBodyKind::Planet,
                parent: None,
                orbit: orbit(1e9, 1e7),
            },
            RailsBody {
                kind: RailsBodyKind::Moon,
                parent: Some(0),
                orbit: orbit(20_000.0, 60_000.0),
            },
            RailsBody {
                kind: RailsBodyKind::Station,
                parent: Some(0),
                orbit: orbit(6_500.0, 4_000.0),
            },
        ])
        .unwrap();
        let states = ephemeris.sample(0.0);
        Self {
            ephemeris,
            states,
            gravity: vec![
                GravityWell::new(0, DVec3::ZERO, planet::planet_radius() as f64, 1.0),
                // Preserve the demo moon's authored 1 m/s² surface pull.
                GravityWell::new(1, DVec3::ZERO, 500.0, 0.04),
            ],
        }
    }

    /// The sole gameplay gravity policy for actors and assistance. Absence of
    /// an anchor also defines space; no separate altitude cutoff is maintained.
    pub fn gravity_at(&self, global_position: DVec3) -> GravityQuery {
        anchor_gravity_at(
            self.gravity.iter().map(|well| GravityWell {
                center: self.states[well.body_id].position,
                ..*well
            }),
            global_position,
        )
    }
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct FlightTelemetry {
    pub peak_command_acceleration: f64,
    pub peak_command_angular_acceleration: f64,
    pub peak_speed: f32,
    pub peak_angular_speed: f32,
    /// Post-solver clips are safety impulses, NOT bounded controller acceleration.
    pub safety_clips: u64,
}

pub struct PaleBlueDotPlugin;

impl Plugin for PaleBlueDotPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "desktop")]
        app.init_resource::<controls::MenuOpen>()
            .init_resource::<controls::PickerKey>()
            .init_resource::<controls::KeyBinds>()
            .init_resource::<interact::Interact>()
            .configure_sets(
                PostUpdate,
                (interact::InteractSet::Offer, interact::InteractSet::Resolve).chain(),
            )
            .add_systems(
                PostUpdate,
                interact::resolve.in_set(interact::InteractSet::Resolve),
            )
            .add_systems(
                PreUpdate,
                (
                    // First, so every reader after it reads the rebinds.
                    controls::remap_keys.after(bevy::input::InputSystems),
                    controls::read_picker_key.after(controls::remap_keys),
                ),
            );
        app.init_resource::<SimulationClock>()
            .init_resource::<PhysicsFrame>()
            .init_resource::<FlightTelemetry>()
            .insert_resource(CelestialScene::vacuum())
            .insert_resource(Gravity(Vec3::ZERO))
            // Avian optimizes its collider trees in place, not in a task on
            // the async pool: the game's fine-set builds and town cuts fill
            // that pool, and the step blocked on the task behind them for
            // 13-47 ms at each landing (`descent-spikes`). Five colliders
            // optimize in microseconds.
            .insert_resource(ColliderTreeOptimization {
                use_async_tasks: false,
                ..default()
            })
            // Avian has advanced its own clock before this schedule runs. Forces,
            // ephemerides and frame motion therefore share pause/time-scale rules.
            .add_systems(
                PhysicsSchedule,
                apply_ship_controls
                    .after(PhysicsStepSystems::First)
                    .before(PhysicsStepSystems::BroadPhase),
            )
            .add_systems(
                PhysicsSchedule,
                (enforce_safety_envelope, publish_simulation_state)
                    .chain()
                    .in_set(PhysicsStepSystems::Last),
            );
    }
}

fn apply_ship_controls(
    time: Res<Time<Physics>>,
    frame: Res<PhysicsFrame>,
    scene: Res<CelestialScene>,
    mut telemetry: ResMut<FlightTelemetry>,
    mut ships: Query<(&ShipController, &mut LastFlightCommand, Forces)>,
) {
    for (controller, mut last_command, mut forces) in &mut ships {
        let global_position = frame.0.origin + forces.position().0.as_dvec3();
        let motion = FlightMotion {
            orientation: forces.rotation().0.as_dquat(),
            velocity: forces.linear_velocity().as_dvec3(),
            angular_velocity: forces.angular_velocity().as_dvec3(),
        };
        let command = control_acceleration(
            motion,
            controller.input,
            scene.gravity_at(global_position).acceleration(),
            controller.limits,
            time.delta_secs_f64(),
        );
        telemetry.peak_command_acceleration = telemetry
            .peak_command_acceleration
            .max(command.linear.length());
        telemetry.peak_command_angular_acceleration = telemetry
            .peak_command_angular_acceleration
            .max(command.angular.length());
        forces.apply_linear_acceleration(command.linear.as_vec3());
        forces.apply_angular_acceleration(command.angular.as_vec3());
        last_command.0 = command;
    }
}

fn enforce_safety_envelope(
    mut telemetry: ResMut<FlightTelemetry>,
    mut ships: Query<
        (
            &mut LinearVelocity,
            &mut AngularVelocity,
            &MaxLinearSpeed,
            &MaxAngularSpeed,
        ),
        With<ShipController>,
    >,
) {
    for (mut linear, mut angular, linear_limit, angular_limit) in &mut ships {
        let safe_linear = linear.0.clamp_length_max(linear_limit.0);
        let safe_angular = angular.0.clamp_length_max(angular_limit.0);
        if safe_linear != linear.0 || safe_angular != angular.0 {
            telemetry.safety_clips += 1;
        }
        // Avian already caps during integration; this closes the post-contact gap.
        linear.0 = safe_linear;
        angular.0 = safe_angular;
        telemetry.peak_speed = telemetry.peak_speed.max(linear.0.length());
        telemetry.peak_angular_speed = telemetry.peak_angular_speed.max(angular.0.length());
    }
}

fn publish_simulation_state(
    time: Res<Time<Physics>>,
    mut clock: ResMut<SimulationClock>,
    mut frame: ResMut<PhysicsFrame>,
    mut scene: ResMut<CelestialScene>,
    mut ships: Query<(&Position, &LinearVelocity, &mut GlobalShipState)>,
) {
    clock.ticks += 1;
    // Time<Physics> accumulates Duration, including changes of timestep or speed.
    clock.seconds = time.elapsed_secs_f64();
    frame.0 = frame.0.advanced(time.delta_secs_f64());
    let scene = scene.as_mut();
    scene
        .ephemeris
        .sample_into(clock.seconds, &mut scene.states);
    for (position, velocity, mut global) in &mut ships {
        global.0 = frame.0.to_global(KinematicState {
            position: position.0.as_dvec3(),
            velocity: velocity.0.as_dvec3(),
        });
    }
}

/// Returns a finite-step, manually clocked app; no window, renderer, or GPU needed.
pub fn headless_app() -> App {
    let mut app = App::new();
    let step = Duration::from_secs_f64(1.0 / FIXED_HZ);
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsPlugins::default(),
        PaleBlueDotPlugin,
    ))
    .insert_resource(Time::<Fixed>::from_duration(step))
    .insert_resource(TimeUpdateStrategy::ManualDuration(step))
    .insert_resource(SubstepCount(4));
    app
}

pub fn spawn_ship(world: &mut World, position: Vec3, controller: ShipController) -> Entity {
    assert!(controller.limits.validate().is_ok());
    assert!(controller.limits.speed <= SAFETY_SPEED as f64);
    assert!(controller.limits.angular_speed <= SAFETY_ANGULAR_SPEED as f64);
    let frame = world.resource::<PhysicsFrame>().0;
    world
        .spawn((
            Name::new("Survey skiff"),
            RigidBody::Dynamic,
            Collider::sphere(0.75),
            Mass(1_000.0),
            AngularInertia::new(Vec3::splat(800.0)),
            Position(position),
            Rotation(Quat::IDENTITY),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            MaxLinearSpeed(SAFETY_SPEED),
            MaxAngularSpeed(SAFETY_ANGULAR_SPEED),
            SleepingDisabled,
            controller,
            LastFlightCommand::default(),
            GlobalShipState(frame.to_global(KinematicState {
                position: position.as_dvec3(),
                velocity: DVec3::ZERO,
            })),
        ))
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn initialized_app() -> App {
        let mut app = headless_app();
        app.finish();
        app.cleanup();
        app.update(); // Bevy's first time update establishes the epoch (delta=0).
        app
    }

    #[test]
    fn avian_integrates_constant_acceleration_exactly_once() {
        let mut app = initialized_app();
        let controller = ShipController {
            input: FlightInput {
                thrust: DVec3::X,
                inertial_dampeners: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let ship = spawn_ship(app.world_mut(), Vec3::ZERO, controller);
        for _ in 0..60 {
            app.update();
        }
        let body = app.world().entity(ship);
        let velocity = body.get::<LinearVelocity>().unwrap().0;
        let position = body.get::<Position>().unwrap().0;
        assert!((velocity.x - 20.0).abs() < 0.002, "velocity={velocity:?}");
        assert!((position.x - 10.0).abs() < 0.1, "position={position:?}");
        assert!(position.y.abs() < 1e-5);
        assert_eq!(app.world().resource::<SimulationClock>().ticks, 60);
    }

    #[test]
    fn time_scaling_stopping_and_timestep_changes_keep_all_clocks_together() {
        let mut app = initialized_app();
        let controller = ShipController {
            input: FlightInput {
                thrust: DVec3::X,
                inertial_dampeners: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let ship = spawn_ship(app.world_mut(), Vec3::ZERO, controller);
        app.world_mut()
            .resource_mut::<Time<Physics>>()
            .set_relative_speed(0.5);
        for _ in 0..60 {
            app.update();
        }
        assert!((app.world().resource::<SimulationClock>().seconds - 0.5).abs() < 1e-6);
        assert!(
            (app.world()
                .entity(ship)
                .get::<LinearVelocity>()
                .unwrap()
                .0
                .x
                - 10.0)
                .abs()
                < 0.002
        );
        let stopped_position = app.world().entity(ship).get::<Position>().unwrap().0;
        app.world_mut()
            .resource_mut::<Time<Physics>>()
            .set_relative_speed(0.0);
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(
            app.world().entity(ship).get::<Position>().unwrap().0,
            stopped_position
        );
        assert_eq!(app.world().resource::<SimulationClock>().ticks, 60);
        app.world_mut()
            .resource_mut::<Time<Physics>>()
            .set_relative_speed(1.0);
        let faster_step = Duration::from_secs_f64(1.0 / 120.0);
        app.insert_resource(Time::<Fixed>::from_duration(faster_step));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(faster_step));
        for _ in 0..60 {
            app.update();
        }
        assert!((app.world().resource::<SimulationClock>().seconds - 1.0).abs() < 1e-6);
        assert!(
            (app.world()
                .entity(ship)
                .get::<LinearVelocity>()
                .unwrap()
                .0
                .x
                - 20.0)
                .abs()
                < 0.003
        );
        assert_eq!(app.world().resource::<SimulationClock>().ticks, 120);
    }

    #[test]
    fn local_collision_stops_a_ship_instead_of_flying_through_a_wall() {
        let mut app = initialized_app();
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(1.0, 20.0, 20.0),
            Position(Vec3::X * 6.0),
        ));
        let controller = ShipController {
            input: FlightInput {
                inertial_dampeners: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let ship = spawn_ship(app.world_mut(), Vec3::ZERO, controller);
        app.world_mut()
            .entity_mut(ship)
            .insert(LinearVelocity(Vec3::X * 10.0));
        for _ in 0..120 {
            app.update();
        }
        let body = app.world().entity(ship);
        let position = body.get::<Position>().unwrap().0;
        assert!(
            position.x > 3.0 && position.x < 5.0,
            "position={position:?}"
        );
        assert!(body.get::<LinearVelocity>().unwrap().0.x < 0.2);
    }

    #[test]
    fn quaternion_rotation_and_safety_limits_remain_valid_under_sustained_input() {
        let mut app = initialized_app();
        let controller = ShipController {
            input: FlightInput {
                thrust: DVec3::ONE,
                rotation: DVec3::Y,
                inertial_dampeners: false,
                rotational_dampeners: false,
            },
            ..Default::default()
        };
        let ship = spawn_ship(app.world_mut(), Vec3::ZERO, controller);
        for _ in 0..600 {
            app.update();
        }
        let body = app.world().entity(ship);
        let rotation = body.get::<Rotation>().unwrap().0;
        assert!((rotation.length() - 1.0).abs() < 1e-4);
        assert!(rotation.angle_between(Quat::IDENTITY) > 0.1);
        assert!(body.get::<LinearVelocity>().unwrap().0.length() <= 120.001);
        assert!(body.get::<AngularVelocity>().unwrap().0.length() <= 1.5001);
        let telemetry = app.world().resource::<FlightTelemetry>();
        assert!(telemetry.peak_command_acceleration <= 20.0 + 1e-8);
        assert!(telemetry.peak_command_angular_acceleration <= 3.0 + 1e-8);
    }
}
