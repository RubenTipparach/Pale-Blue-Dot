//! The intro cutscene in the engine (`intro-cutscene` design 23d, e and g),
//! step 2: the voyage through Aubade played in the game's own frames.
//!
//! - **The timeline** is one [`IntroCutscene`] resource, the only writer of
//!   the camera while it plays. `Screen::Cutscene` holds every input through
//!   `MenuOpen`; Escape skips it.
//! - **The route and the rig** are `pbd_core::intro`'s, sampled from the
//!   cutscene's own clock. Their places are f64 in the system frame; each
//!   frame they are carried into the planet's by the sky rotation and made
//!   render-local by the floating origin before the cast to f32, as
//!   `scene::move_bodies` does. The world clock is held while it plays, so
//!   the bodies stand where the route was planned round them.
//! - **The render origin follows the camera** (`render_origin::rebase` moves
//!   it to the camera's cell each frame). Shifting every root by thousands of
//!   km in f32 would round the camp's props by up to a metre, so the roots
//!   are noted when it starts and put back exactly when it ends.
//! - **Warm before it plays** (design 23e): a black hold while the bodies'
//!   maps load and the camera is swept along the route behind it, until the
//!   pipeline cache has been quiet for 15 frames; then `INTRO_WARMED`,
//!   `INTRO_PLAY` and a fade in. `INTRO_DONE` or `INTRO_SKIPPED` at the end.
//!
//! The first sleep in a bedroll in a world starts it (`survival_places`),
//! once per world (`WorldSave::intro_played`); `--intro` plays it at once,
//! and `--cutscene-done` marks it played.

use std::collections::HashMap;
use std::sync::Arc;

use avian3d::prelude::{Position, RigidBody};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use pbd_core::intro::{Start, Voyage};

use super::menu::Screen;

/// Frames the pipeline cache must stay quiet before the voyage plays (the
/// loading screen's own count).
const QUIET_FRAMES: u32 = 15;

/// The fewest warm frames: the sweep along the route and a few still ones.
const MIN_WARM_FRAMES: u32 = 30;

/// The longest the black hold may last before it plays anyway, frames.
const WARM_CAP_FRAMES: u32 = 1_800;

/// Seconds of the route the warm-up's sweep moves the camera each frame.
const SWEEP_STEP_S: f64 = 2.0;

/// The climb over home is held at a few places on the way up, this many
/// frames each, so what the world builds round the camera there (props and
/// kits seen from the air) is drawn once, and compiled, behind the black.
const CLIMB_HOLD_FRAMES: u32 = 20;

/// The places on the climb it is held at, s into the voyage.
const CLIMB_HOLDS_S: [f64; 7] = [0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0];

/// Where the warm-up's camera is at warm frame `frame`: held at each place
/// on the climb, then swept along the rest, then back at the start. `None`
/// once the sweep is over.
fn sweep_t(frame: u32, duration: f64) -> Option<f64> {
    let held = CLIMB_HOLDS_S.len() as u32 * CLIMB_HOLD_FRAMES;
    if frame < held {
        return Some(CLIMB_HOLDS_S[(frame / CLIMB_HOLD_FRAMES) as usize].min(duration));
    }
    let t = CLIMB_HOLDS_S[CLIMB_HOLDS_S.len() - 1] + f64::from(frame - held) * SWEEP_STEP_S;
    (t <= duration).then_some(t)
}

/// The fade in from black, s.
const FADE_IN_S: f64 = 1.0;

/// Where the cutscene is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IntroState {
    /// Not started (or not asked for).
    #[default]
    Idle,
    /// The black hold: loading and compiling.
    Warming,
    Playing,
    Done,
}

/// The roots and the render origin as they were when the cutscene took the
/// camera, so they are put back exactly.
struct Saved {
    /// The render origin less the physics frame's, so a rebase of the
    /// local (sim) origin in between changes nothing.
    origin_scene: DVec3,
    roots: HashMap<Entity, Vec3>,
}

/// The intro cutscene's timeline.
#[derive(Resource, Default)]
pub struct IntroCutscene {
    /// Seconds into the voyage.
    pub t: f64,
    pub state: IntroState,
    /// `--intro`: start it once the world is ready.
    pub armed: bool,
    voyage: Option<Arc<Voyage>>,
    /// System frame to planet frame at the held clock.
    turn: DQuat,
    warm_frames: u32,
    quiet: u32,
    clock_ran: bool,
    skipped: bool,
    saved: Option<Saved>,
    /// Started by a sleep: the night's seconds, put on the clock and the
    /// sleep counted for the missions when it ends.
    after_sleep: Option<f32>,
    /// `--cutscene-done`: mark it played in the world once it is open.
    mark_done: bool,
}

impl IntroCutscene {
    /// Armed by `--intro`: it starts once the world is ready.
    pub fn armed(armed: bool, mark_done: bool) -> Self {
        Self {
            armed,
            mark_done,
            ..default()
        }
    }

    /// Whether a sleep can start it now: nothing of it is playing.
    pub fn can_start(&self) -> bool {
        matches!(self.state, IntroState::Idle | IntroState::Done)
            && self.voyage.is_none()
            && self.saved.is_none()
    }

    /// Start it from a sleep of `secs` (`intro-cutscene` design 23g): the
    /// clock stays at the hour slept in while it plays and is moved on by
    /// the night when it ends or is skipped, and the sleep is counted then.
    pub fn start_after_sleep(&mut self, secs: f32) {
        self.state = IntroState::Idle;
        self.armed = true;
        self.after_sleep = Some(secs);
    }

    /// The voyage time the camera is at: the sweep while warming.
    fn shown_t(&self) -> f64 {
        if self.state != IntroState::Warming {
            return self.t;
        }
        let duration = self.voyage.as_ref().map_or(0.0, |v| v.duration);
        sweep_t(self.warm_frames, duration).unwrap_or(0.0)
    }

    fn driving(&self) -> bool {
        matches!(self.state, IntroState::Warming | IntroState::Playing) && self.voyage.is_some()
    }
}

/// The black over the screen while it warms, and the fade in.
#[derive(Component)]
pub struct IntroBlack;

/// The stand-in saucer (step 3 bakes the real one).
#[derive(Component)]
pub struct IntroSaucer;

/// Start it: the black hold, the screen, the clock held, the voyage planned
/// from the walker's place.
#[allow(clippy::too_many_arguments)]
pub fn start(
    mut commands: Commands,
    mut intro: ResMut<IntroCutscene>,
    mut screen: ResMut<Screen>,
    mut sun: ResMut<pbd_app::sky::Sun>,
    aubade: Res<super::scene::Aubade>,
    physics: Res<pbd_app::PhysicsFrame>,
    walkers: Query<&Position, With<pbd_app::walking::Walker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    save: Option<ResMut<pbd_app::saves::WorldSave>>,
) {
    if std::mem::take(&mut intro.mark_done)
        && let Some(mut save) = save
    {
        save.mark_intro_played();
        info!("INTRO marked played (--cutscene-done)");
    }
    if !intro.armed || intro.state != IntroState::Idle {
        return;
    }
    intro.armed = false;
    // The camp: the walker's place, planet-centred in f64 before anything is cast.
    let camp = walkers
        .iter()
        .next()
        .map_or(DVec3::Y * pbd_core::intro::HOME_RADIUS_M, |p| {
            p.0.as_dvec3() + physics.0.origin
        });
    let clock = sun.clock;
    let turn = clock.sky_from_system().as_dquat();
    let start = Start {
        clock,
        camp_up: turn.inverse() * camp.normalize(),
        ground_m: camp.length().max(pbd_core::intro::HOME_RADIUS_M),
    };
    let began = std::time::Instant::now();
    let voyage = Voyage::new(&aubade.0, start);
    info!(
        "INTRO_START voyage {:.1} s, {} waypoints, planned in {:.0} ms",
        voyage.duration,
        voyage.waypoints.len(),
        began.elapsed().as_secs_f64() * 1e3
    );
    intro.voyage = Some(Arc::new(voyage));
    intro.turn = turn;
    intro.t = 0.0;
    intro.warm_frames = 0;
    intro.quiet = 0;
    intro.skipped = false;
    intro.clock_ran = std::mem::replace(&mut sun.running, false);
    intro.state = IntroState::Warming;
    *screen = Screen::Cutscene;
    commands.spawn((
        IntroBlack,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::BLACK),
        GlobalZIndex(5_000),
    ));
    // The stand-in saucer: a flattened disc and a dome, its own lamps lit (in
    // space there is no light field to read; design 23g).
    let hull = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.6, 0.62),
        metallic: 0.6,
        perceptual_roughness: 0.5,
        emissive: LinearRgba::rgb(0.05, 0.12, 0.1),
        ..default()
    });
    let dome = materials.add(StandardMaterial {
        base_color: Color::srgb(0.48, 0.58, 0.54),
        perceptual_roughness: 0.7,
        emissive: LinearRgba::rgb(0.9, 0.75, 0.45),
        ..default()
    });
    commands
        .spawn((
            IntroSaucer,
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            Visibility::Visible,
            bevy::camera::visibility::NoFrustumCulling,
        ))
        .with_children(|saucer| {
            saucer.spawn((
                Mesh3d(meshes.add(Sphere::new(4.5).mesh().uv(48, 24))),
                MeshMaterial3d(hull),
                Transform::from_scale(Vec3::new(1.0, 0.18, 1.0)),
                bevy::camera::visibility::NoFrustumCulling,
            ));
            saucer.spawn((
                Mesh3d(meshes.add(Sphere::new(1.5).mesh().uv(32, 16))),
                MeshMaterial3d(dome),
                Transform::from_xyz(0.0, 0.7, 0.0).with_scale(Vec3::new(1.0, 0.8, 1.0)),
                bevy::camera::visibility::NoFrustumCulling,
            ));
        });
}

/// Note every root render transform and the render origin, the first frame
/// the cutscene has the camera (before it moves it), so `finish` can put
/// them back exactly.
pub fn save_roots(world: &mut World) {
    let needs = world
        .get_resource::<IntroCutscene>()
        .is_some_and(|i| i.driving() && i.saved.is_none());
    if !needs {
        return;
    }
    let origin = world
        .get_resource::<pbd_app::planet::PlanetRenderFrame>()
        .map_or(DVec3::ZERO, |f| f.origin);
    let physics = world.resource::<pbd_app::PhysicsFrame>().0.origin;
    let mut roots = world.query_filtered::<(Entity, &Transform), (
        Without<ChildOf>,
        Without<RigidBody>,
        Without<Node>,
        Without<Camera3d>,
    )>();
    let roots: HashMap<Entity, Vec3> = roots.iter(world).map(|(e, t)| (e, t.translation)).collect();
    info!("INTRO_SAVED {} roots", roots.len());
    world.resource_mut::<IntroCutscene>().saved = Some(Saved {
        origin_scene: origin + physics,
        roots,
    });
}

/// Escape skips it. Before the menus' own Escape, which it consumes.
pub fn skip(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    screen: Res<Screen>,
    mut intro: ResMut<IntroCutscene>,
) {
    if *screen == Screen::Cutscene
        && matches!(intro.state, IntroState::Warming | IntroState::Playing)
        && keys.just_pressed(KeyCode::Escape)
    {
        keys.clear_just_pressed(KeyCode::Escape);
        intro.skipped = true;
        intro.state = IntroState::Done;
    }
}

/// The black hold and the clock: warm until the maps are in and the
/// pipelines quiet, then play, fading in; done at the voyage's end.
#[allow(clippy::too_many_arguments)]
pub fn advance(
    time: Res<Time>,
    assets: Res<AssetServer>,
    watch: Res<pbd_app::loading::PipelineWatch>,
    mut intro: ResMut<IntroCutscene>,
    bodies: Query<&MeshMaterial3d<StandardMaterial>, With<super::scene::SystemBody>>,
    materials: Res<Assets<StandardMaterial>>,
    mut black: Query<&mut BackgroundColor, With<IntroBlack>>,
    count: Option<Res<pbd_app::loading::FrameCount>>,
) {
    let frame = count.map_or(0, |c| c.0);
    let Some(duration) = intro.voyage.as_ref().map(|v| v.duration) else {
        return;
    };
    match intro.state {
        IntroState::Warming => {
            intro.warm_frames += 1;
            intro.quiet = if watch.waiting() == 0 {
                intro.quiet + 1
            } else {
                0
            };
            let maps = bodies.iter().all(|m| {
                materials
                    .get(&m.0)
                    .and_then(|m| m.base_color_texture.as_ref())
                    .is_none_or(|t| assets.is_loaded_with_dependencies(t))
            });
            let swept = sweep_t(intro.warm_frames, duration).is_none();
            let warm = maps && swept && intro.quiet >= QUIET_FRAMES;
            if (warm && intro.warm_frames >= MIN_WARM_FRAMES)
                || intro.warm_frames >= WARM_CAP_FRAMES
            {
                if !warm {
                    warn!(
                        "INTRO warm-up capped: maps {maps}, {} pipelines waiting",
                        watch.waiting()
                    );
                }
                info!("INTRO_WARMED frames={}", intro.warm_frames);
                info!("INTRO_PLAY frame={frame}");
                intro.state = IntroState::Playing;
                intro.t = 0.0;
            }
        }
        IntroState::Playing => {
            intro.t += time.delta_secs_f64();
            let alpha = (1.0 - intro.t / FADE_IN_S).clamp(0.0, 1.0) as f32;
            for mut colour in &mut black {
                colour.0 = Color::BLACK.with_alpha(alpha);
            }
            if intro.t >= duration {
                intro.t = duration;
                intro.state = IntroState::Done;
            }
        }
        IntroState::Idle | IntroState::Done => {}
    }
}

/// Done or skipped: the screen back to play, the clock running again, the
/// cutscene's own things gone, and the roots and render origin put back as
/// they were, so the camera returns to the walker in the frame it left.
pub fn finish(world: &mut World) {
    let done = world
        .get_resource::<IntroCutscene>()
        .is_some_and(|i| i.state == IntroState::Done && (i.voyage.is_some() || i.saved.is_some()));
    if !done {
        return;
    }
    let (skipped, clock_ran, saved, t, slept) = {
        let mut intro = world.resource_mut::<IntroCutscene>();
        intro.voyage = None;
        (
            intro.skipped,
            intro.clock_ran,
            intro.saved.take(),
            intro.t,
            intro.after_sleep.take(),
        )
    };
    if skipped {
        info!("INTRO_SKIPPED at {t:.2} s");
    } else {
        info!("INTRO_DONE at {t:.2} s");
    }
    *world.resource_mut::<Screen>() = Screen::Playing;
    if let Some(mut sun) = world.get_resource_mut::<pbd_app::sky::Sun>() {
        if clock_ran {
            sun.running = true;
        }
        // The night slept through under it, as a sleep without it moves the clock.
        if let Some(secs) = slept {
            sun.clock.advance(secs);
            info!("SLEPT under the intro to {:.2}", sun.clock.hour());
        }
    }
    if slept.is_some() {
        world.write_message(pbd_app::missions::Did::new(
            pbd_core::missions::Kind::Sleep,
            "bedroll",
            1,
        ));
    }
    let mut ours = world.query_filtered::<Entity, Or<(With<IntroBlack>, With<IntroSaucer>)>>();
    for entity in ours.iter(world).collect::<Vec<_>>() {
        world.entity_mut(entity).despawn();
    }
    let Some(saved) = saved else {
        return;
    };
    let physics = world.resource::<pbd_app::PhysicsFrame>().0.origin;
    let origin = saved.origin_scene - physics;
    let Some(mut frame) = world.get_resource_mut::<pbd_app::planet::PlanetRenderFrame>() else {
        return;
    };
    let delta = origin - frame.origin;
    frame.origin = origin;
    frame.center -= delta;
    let shift = delta.as_vec3();
    let mut roots = world.query_filtered::<(Entity, &mut Transform), (
        Without<ChildOf>,
        Without<RigidBody>,
        Without<Node>,
    )>();
    let mut restored = 0_usize;
    for (entity, mut transform) in roots.iter_mut(world) {
        if let Some(at) = saved.roots.get(&entity) {
            transform.translation = *at;
            restored += 1;
        } else {
            // spawned while it played (or a camera): moved as a rebase would
            transform.translation -= shift;
        }
    }
    let mut globals =
        world.query_filtered::<&mut GlobalTransform, (Without<RigidBody>, Without<Node>)>();
    for mut global in globals.iter_mut(world) {
        let mut affine = global.affine();
        affine.translation -= bevy::math::Vec3A::from(shift);
        *global = GlobalTransform::from(affine);
    }
    info!(
        "INTRO_RESTORED {restored} roots, origin moved {:.0} m",
        delta.length()
    );
}

/// The system frame's `p` in render space: into the planet's frame by the
/// sky's turn, less the physics frame's origin and the render origin, in f64
/// before the cast (as `scene::move_bodies`).
fn render_of(
    turn: DQuat,
    p: DVec3,
    physics: &pbd_app::PhysicsFrame,
    render: &pbd_app::planet::PlanetRenderFrame,
) -> Vec3 {
    (turn * p - physics.0.origin - render.origin).as_vec3()
}

type Cameras<'w, 's> = Query<
    'w,
    's,
    (&'static Camera, &'static mut Transform),
    (With<Camera3d>, Without<IntroSaucer>),
>;
type Saucers<'w, 's> =
    Query<'w, 's, &'static mut Transform, (With<IntroSaucer>, Without<Camera3d>)>;

/// The camera and the saucer where the voyage has them.
fn place(
    intro: &IntroCutscene,
    physics: &pbd_app::PhysicsFrame,
    render: &pbd_app::planet::PlanetRenderFrame,
    cameras: &mut Cameras,
    saucers: &mut Saucers,
) {
    if !intro.driving() {
        return;
    }
    let Some(voyage) = intro.voyage.as_ref() else {
        return;
    };
    let t = intro.shown_t();
    let (eye, look) = voyage.camera_at(t);
    let (ship, attitude) = voyage.saucer_at(t);
    for (camera, mut transform) in cameras.iter_mut() {
        if camera.is_active {
            transform.translation = render_of(intro.turn, eye, physics, render);
            transform.rotation = (intro.turn * look).as_quat();
        }
    }
    for mut transform in saucers.iter_mut() {
        transform.translation = render_of(intro.turn, ship, physics, render);
        transform.rotation = (intro.turn * attitude).as_quat();
    }
}

/// The camera where the voyage has it, after the walker's and the flight
/// camera's and before the render origin's rebase, so the origin follows it.
pub fn lead(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut cameras: Cameras,
    mut saucers: Saucers,
) {
    place(&intro, &physics, &render, &mut cameras, &mut saucers);
}

/// Again after the rebase, so what is drawn is cast from f64 against this
/// frame's origin rather than shifted in f32.
pub fn settle(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut cameras: Cameras,
    mut saucers: Saucers,
) {
    place(&intro, &physics, &render, &mut cameras, &mut saucers);
}
