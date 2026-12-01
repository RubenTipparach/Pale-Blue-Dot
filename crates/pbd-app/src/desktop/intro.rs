//! The intro cutscene in the engine (`intro-cutscene` design 23d to k):
//! Asleep, The beam and Aboard (`intro_shots`), then the voyage through
//! Aubade, played in the game's own frames, with the aliens' lines, the
//! music and the effects (`intro_talk`).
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

use super::intro_shots::{self as shots, Camp, Sleeper, VOYAGE_AT};
use super::intro_talk::{self as talk, Line};
use super::menu::Screen;

/// The sleeper's and the aliens' figures, as the townsfolk kit's visitors.
const SLEEPER: u32 = 4_000_000_001;
const ZIB_QUO: [u32; 2] = [4_000_000_002, 4_000_000_003];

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

/// The opening's shots are held too, so the bedroll, the beam, the cabin
/// and the aliens are drawn, and compiled, behind the black: s into the
/// cutscene.
const OPENING_HOLDS_S: [f64; 5] = [3.0, 7.6, 12.0, 17.0, 24.0];

/// Where the warm-up's camera is at warm frame `frame`, s into the
/// cutscene: held at each of the opening's shots and each place on the
/// climb, then swept along the rest of the voyage, then back at the start.
/// `None` once the sweep is over.
fn sweep_t(frame: u32, voyage: f64) -> Option<f64> {
    let holds: Vec<f64> = OPENING_HOLDS_S
        .iter()
        .copied()
        .chain(CLIMB_HOLDS_S.iter().map(|c| VOYAGE_AT + c.min(voyage)))
        .collect();
    let held = holds.len() as u32 * CLIMB_HOLD_FRAMES;
    if frame < held {
        return Some(holds[(frame / CLIMB_HOLD_FRAMES) as usize]);
    }
    let t =
        VOYAGE_AT + CLIMB_HOLDS_S[CLIMB_HOLDS_S.len() - 1] + f64::from(frame - held) * SWEEP_STEP_S;
    (t <= VOYAGE_AT + voyage).then_some(t)
}

/// The saucer's outer ring's turn, rad/s: slow over the camp, fast between
/// the worlds (M41's 0.8 and 6).
const RING_SLOW_RAD_S: f64 = 0.8;
const RING_RAD_S: f64 = 6.0;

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
    /// Seconds into the cutscene.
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
    /// The camp the opening is shot round.
    camp: Option<Camp>,
    /// The aliens' lines, timed.
    lines: Vec<Line>,
    /// The one-shot effects, timed, and the next to fire.
    shots: Vec<(f64, &'static str, f32)>,
    next_shot: usize,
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

    /// The cutscene's whole length, s.
    fn total(&self) -> f64 {
        VOYAGE_AT + self.voyage.as_ref().map_or(0.0, |v| v.duration)
    }

    /// The time the camera is at, s into the cutscene: the sweep while
    /// warming.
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
    mut save: Option<ResMut<pbd_app::saves::WorldSave>>,
    assets: Res<AssetServer>,
    kit: Option<Res<pbd_app::ui_kit::UiKit>>,
) {
    if std::mem::take(&mut intro.mark_done)
        && let Some(save) = save.as_deref_mut()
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
    // The camp the opening is shot round: the walker's feet, and the bedroll
    // if one is laid (its head at its facing; the body lies back from it).
    let up = camp.normalize();
    let feet = camp - up * f64::from(pbd_app::walking::HALF_HEIGHT);
    let laid = save
        .as_deref()
        .and_then(pbd_app::survival::places::bedroll)
        .and_then(|b| Some((b.at?.pos, DVec3::from(Vec3::from_array(b.facing)))));
    let shot_camp = match laid {
        Some((at, facing)) => Camp::new(feet, facing, at + facing * 0.8, -facing),
        None => {
            let x = up.any_orthonormal_vector();
            Camp::new(feet, x, feet + x * 0.9, -x)
        }
    };
    // The beam's wide shot on the side where the ground is lowest.
    let base = feet.length();
    let shot_camp = shot_camp.with_third(|p| {
        f64::from(pbd_app::planet::PLANET_RADIUS)
            + f64::from(pbd_app::planet::surface_height(p.normalize().as_vec3()))
            - base
    });
    let began = std::time::Instant::now();
    let voyage = Voyage::new(&aubade.0, start);
    intro.lines = talk::schedule(&voyage);
    intro.shots = talk::shots(&voyage);
    intro.next_shot = 0;
    intro.camp = Some(shot_camp);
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
    // The baked saucer (design 23i), placed every frame by `place`.
    let root = commands
        .spawn((
            IntroSaucer,
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            Visibility::Visible,
            bevy::camera::visibility::NoFrustumCulling,
        ))
        .id();
    super::intro_models::spawn_saucer(&mut commands, root, &assets, &mut meshes, &mut materials);
    super::intro_models::spawn_beam(&mut commands, root, &mut meshes, &mut materials);
    // The cabin (design 23i), shown aboard.
    let cabin = commands
        .spawn((
            IntroCabin,
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            Visibility::Hidden,
        ))
        .id();
    super::intro_models::spawn_cabin(&mut commands, cabin, &assets, &mut meshes, &mut materials);
    // The white of the beam's top and the dialog bar, over the world.
    commands.spawn((
        IntroFlash,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(4_900),
    ));
    if let Some(kit) = kit {
        let bar = talk::spawn_bar(&mut commands, &kit);
        commands.entity(bar).insert(IntroUi);
    }
}

/// The cabin's root.
#[derive(Component)]
pub struct IntroCabin;

/// The white flash over the screen as the player passes into the well.
#[derive(Component)]
pub struct IntroFlash;

/// The cutscene's own UI, gone with it.
#[derive(Component)]
pub struct IntroUi;

/// The saucer's outer ring turns (design 13): slowly over the camp, fast
/// between the worlds, as M41's does.
pub fn spin_ring(
    intro: Res<IntroCutscene>,
    mut rings: Query<&mut Transform, With<super::intro_models::SaucerRing>>,
) {
    let t = intro.shown_t();
    let angle = if t < VOYAGE_AT {
        t * RING_SLOW_RAD_S
    } else {
        VOYAGE_AT * RING_SLOW_RAD_S + (t - VOYAGE_AT) * RING_RAD_S
    };
    for mut ring in &mut rings {
        ring.rotation = Quat::from_rotation_y(angle as f32);
    }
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
    let Some(voyage) = intro.voyage.as_ref().map(|v| v.duration) else {
        return;
    };
    let total = intro.total();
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
            let swept = sweep_t(intro.warm_frames, voyage).is_none();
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
            if intro.t >= total {
                intro.t = total;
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
    if let Some(mut folk) = world.get_resource_mut::<pbd_app::townsfolk::Townsfolk>() {
        for who in [SLEEPER, ZIB_QUO[0], ZIB_QUO[1]] {
            folk.unvisit(who);
        }
    }
    if let Some(mut music) = world.get_resource_mut::<pbd_app::audio::Music>() {
        music.want = None;
    }
    let mut ours = world.query_filtered::<Entity, Or<(
        With<IntroBlack>,
        With<IntroSaucer>,
        With<IntroCabin>,
        With<IntroFlash>,
        With<IntroUi>,
    )>>();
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

/// A planet-frame point in render space: less the physics frame's origin
/// and the render origin, in f64 before the cast (as `scene::move_bodies`).
fn render_of(
    p: DVec3,
    physics: &pbd_app::PhysicsFrame,
    render: &pbd_app::planet::PlanetRenderFrame,
) -> Vec3 {
    (p - physics.0.origin - render.origin).as_vec3()
}

type Cameras<'w, 's> = Query<
    'w,
    's,
    (&'static Camera, &'static mut Transform),
    (With<Camera3d>, Without<IntroSaucer>, Without<IntroCabin>),
>;
type Saucers<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<IntroSaucer>, Without<Camera3d>, Without<IntroCabin>),
>;
type Cabins<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<IntroCabin>, Without<Camera3d>, Without<IntroSaucer>),
>;

/// The camera, the saucer and the cabin where the shot has them, planet
/// frame: the opening's round the camp, then the voyage's, carried from the
/// system frame by the sky's turn.
fn place(
    intro: &IntroCutscene,
    physics: &pbd_app::PhysicsFrame,
    render: &pbd_app::planet::PlanetRenderFrame,
    cameras: &mut Cameras,
    saucers: &mut Saucers,
    cabins: &mut Cabins,
) {
    if !intro.driving() {
        return;
    }
    let (Some(voyage), Some(camp)) = (intro.voyage.as_ref(), intro.camp.as_ref()) else {
        return;
    };
    let t = intro.shown_t();
    let (eye, look, saucer, cabin) = if t < VOYAGE_AT {
        let f = shots::frame(camp, t);
        (f.eye, f.look, f.saucer, f.cabin)
    } else {
        let v = t - VOYAGE_AT;
        let (eye, look) = voyage.camera_at(v);
        let (ship, attitude) = voyage.saucer_at(v);
        (
            intro.turn * eye,
            intro.turn * look,
            Some((intro.turn * ship, intro.turn * attitude)),
            false,
        )
    };
    for (camera, mut transform) in cameras.iter_mut() {
        if camera.is_active {
            transform.translation = render_of(eye, physics, render);
            transform.rotation = look.as_quat();
        }
    }
    for (mut transform, mut shown) in saucers.iter_mut() {
        if let Some((at, turn)) = saucer {
            transform.translation = render_of(at, physics, render);
            transform.rotation = turn.as_quat();
        }
        let want = if saucer.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
    for (mut transform, mut shown) in cabins.iter_mut() {
        transform.translation = render_of(camp.at(shots::CABIN), physics, render);
        transform.rotation = camp.turn().as_quat();
        let want = if cabin {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
}

/// The camera where the shot has it, after the walker's and the flight
/// camera's and before the render origin's rebase, so the origin follows it.
pub fn lead(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut cameras: Cameras,
    mut saucers: Saucers,
    mut cabins: Cabins,
) {
    place(
        &intro,
        &physics,
        &render,
        &mut cameras,
        &mut saucers,
        &mut cabins,
    );
}

/// Again after the rebase, so what is drawn is cast from f64 against this
/// frame's origin rather than shifted in f32.
pub fn settle(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut cameras: Cameras,
    mut saucers: Saucers,
    mut cabins: Cabins,
) {
    place(
        &intro,
        &physics,
        &render,
        &mut cameras,
        &mut saucers,
        &mut cabins,
    );
}

/// The people of the opening: the sleeper on the bedroll and up the beam,
/// in the player's own look; Zib and Quo in the cabin, their mouths moving
/// while their line types.
pub fn stage_people(
    intro: Res<IntroCutscene>,
    look: Option<Res<pbd_app::character::PlayerLook>>,
    folk: Option<ResMut<pbd_app::townsfolk::Townsfolk>>,
    mut was: Local<(bool, bool, Option<usize>)>,
) {
    let Some(mut folk) = folk else {
        return;
    };
    let on = intro.driving() || intro.state == IntroState::Playing;
    let camp = intro.camp.filter(|_| on);
    let t = intro.shown_t();
    let frame = camp.filter(|_| t < VOYAGE_AT).map(|c| shots::frame(&c, t));
    // The sleeper.
    match (camp, frame.map(|f| f.sleeper)) {
        (Some(camp), Some(Sleeper::Lying)) => {
            let me = look.as_deref().map(|l| l.0);
            folk.visit(SLEEPER, camp.pillow, camp.lying, false, me, 0);
            let id = pbd_app::townsfolk::player_id(SLEEPER);
            folk.rest(
                id,
                camp.pillow,
                camp.lying,
                pbd_app::townsfolk::Posture::Lie { top_m: 0.06 },
            );
            folk.set_expression(id, pbd_core::townsfolk::face::Expression::Sleepy, 0.5);
            was.0 = true;
        }
        (Some(_), Some(Sleeper::Lifted { feet, forward })) => {
            let me = look.as_deref().map(|l| l.0);
            let id = pbd_app::townsfolk::player_id(SLEEPER);
            if folk.resting(id).is_some() {
                folk.stand(id);
            }
            folk.visit(SLEEPER, feet, forward, false, me, 0);
            folk.set_expression(id, pbd_core::townsfolk::face::Expression::Surprised, 0.5);
            was.0 = true;
        }
        _ => {
            if std::mem::take(&mut was.0) {
                folk.unvisit(SLEEPER);
            }
        }
    }
    // The aliens, aboard.
    let aboard = frame.is_some_and(|f| f.cabin);
    if let (Some(camp), true) = (camp, aboard) {
        let speaking = talk::speaking(&intro.lines, t);
        for (i, (feet, forward)) in shots::aliens(&camp).into_iter().enumerate() {
            folk.visit(
                ZIB_QUO[i],
                feet,
                forward,
                false,
                Some(pbd_core::townsfolk::look::alien(i as u32)),
                0,
            );
            let id = pbd_app::townsfolk::player_id(ZIB_QUO[i]);
            // Zib happy, Quo thinking, as M41's; the mouth moves while their line types.
            let face = if i == 0 {
                pbd_core::townsfolk::face::Expression::Happy
            } else {
                pbd_core::townsfolk::face::Expression::Thinking
            };
            folk.set_expression(id, face, 0.5);
            folk.set_talking(id, speaking == Some(i));
        }
        was.1 = true;
        was.2 = speaking;
    } else if std::mem::take(&mut was.1) {
        for who in ZIB_QUO {
            folk.unvisit(who);
        }
    }
}

/// The saucer in Tenebris's shadow (design 23l): its hull takes the share
/// of the sun the planet leaves it, its lamp over the hull with it; its
/// glowing lamps, rim and portholes stay lit.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn shade_saucer(
    intro: Res<IntroCutscene>,
    sun: Res<pbd_app::sky::Sun>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    saucers: Query<&Transform, With<IntroSaucer>>,
    parts: Query<&MeshMaterial3d<StandardMaterial>, With<super::intro_models::SaucerPart>>,
    mut lamps: Query<&mut PointLight, With<super::intro_models::HullLamp>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut seen: Local<Option<i8>>,
) {
    if !intro.driving() {
        return;
    }
    let Some(at) = saucers.iter().next() else {
        return;
    };
    // The saucer's planet-frame place, from its render place in f64.
    let p = at.translation.as_dvec3() + render.origin + physics.0.origin;
    let star = sun.clock.sky_from_system().as_dquat()
        * pbd_core::system::System::star_from_home(sun.clock);
    let lit = pbd_core::system::sunlight_past(
        p,
        DVec3::ZERO,
        f64::from(pbd_app::planet::PLANET_RADIUS),
        star,
    ) as f32;
    let tenth = (lit * 10.0).round() as i8;
    if *seen != Some(tenth) {
        *seen = Some(tenth);
        info!(
            "INTRO_SHADE t={:.1} sun on the saucer {lit:.2}",
            intro.shown_t()
        );
    }
    for material in &parts {
        super::scene::shade(&mut materials, &material.0, lit);
    }
    for mut lamp in &mut lamps {
        let want = 600_000.0 * lit;
        if (lamp.intensity - want).abs() > 1.0 {
            lamp.intensity = want;
        }
    }
}

/// The cutscene's lights in the light field (`carried_light::NearLights`,
/// as a talk's light): the saucer's belly on the camp and the sleeper, and
/// the cabin's lamps on the aliens, so they are lit as the ground is
/// (CLAUDE.md, "Everything in the world is lit as the terrain is").
pub fn lights(intro: Res<IntroCutscene>, mut near: ResMut<pbd_app::carried_light::NearLights>) {
    let Some(camp) = intro.camp.as_ref().filter(|_| intro.driving()) else {
        return;
    };
    let t = intro.shown_t();
    if t >= VOYAGE_AT {
        return;
    }
    let mint = [0.345_f32, 0.930, 0.630];
    let warm = [1.0_f32, 0.70, 0.36];
    let light = |at: DVec3, colour: [f32; 3], power: f64, reach: f32| {
        (
            pbd_core::light::Carried {
                at: camp.at(at).as_vec3(),
                colour: colour.map(|c| c * power as f32 * 0.8),
            },
            reach,
        )
    };
    let f = shots::frame(camp, t);
    if f.cabin {
        let cabin = shots::CABIN;
        near.0.extend([
            light(cabin + DVec3::new(0.0, 3.2, 0.0), mint, 1.3, 9.0),
            light(cabin + DVec3::new(0.0, 1.4, -3.6), mint, 1.6, 4.0),
            light(cabin + DVec3::new(4.0, 2.6, 2.0), warm, 0.7, 5.0),
        ]);
    } else if let Some((at, _)) = f.saucer {
        let over = (at - camp.origin).dot(camp.up);
        let come = if t < shots::BEAM_AT {
            (1.0 - (over - shots::HOVER.y) / 57.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let beam = f.beam.0.max(come * 0.6);
        near.0
            .push(light(DVec3::new(0.0, 3.0, 0.0), mint, 2.5 * beam, 16.0));
    }
}

/// The words and the sound: the dialog bar and the warble, the music, the
/// effects' loops and one-shots, the beam and the belly light, the flash.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn stage_sound(
    mut intro: ResMut<IntroCutscene>,
    kit: Option<Res<pbd_app::ui_kit::UiKit>>,
    listener: Option<Res<pbd_app::audio::Listener>>,
    mut sfx: Option<ResMut<pbd_app::audio::Sfx>>,
    mut music: Option<ResMut<pbd_app::audio::Music>>,
    mut shown: Local<talk::Shown>,
    (mut bar, mut name, mut rows): (
        Query<
            &mut Visibility,
            (
                With<talk::DialogBar>,
                Without<super::intro_models::SaucerBeam>,
            ),
        >,
        Query<&mut pbd_app::ui_kit::KitText, With<talk::DialogName>>,
        Query<(&talk::DialogRow, &mut pbd_app::ui_kit::KitText), Without<talk::DialogName>>,
    ),
    mut beams: Query<
        (&mut Transform, &mut Visibility),
        (
            With<super::intro_models::SaucerBeam>,
            Without<talk::DialogBar>,
        ),
    >,
    mut belly: Query<&mut SpotLight, With<super::intro_models::BellyLight>>,
    mut flash: Query<&mut BackgroundColor, With<IntroFlash>>,
) {
    let playing = intro.state == IntroState::Playing;
    let t = intro.shown_t();
    let total = intro.total();
    if let Some(music) = music.as_deref_mut() {
        let want = if playing {
            talk::music_at(t, total)
        } else {
            None
        };
        if music.want.map(|m| m.name) != want.map(|m| m.name) {
            music.want = want;
        }
    }
    let eye = listener.map_or(Vec3::ZERO, |l| l.eye);
    if let (Some(kit), Some(sfx)) = (kit.as_deref(), sfx.as_deref_mut()) {
        talk::show(
            kit,
            &intro.lines,
            playing.then_some(t),
            &mut shown,
            &mut bar,
            &mut name,
            &mut rows,
            sfx,
            eye,
        );
        if playing {
            for (i, (cue, db)) in talk::loops_at(t, total).into_iter().enumerate() {
                sfx.keep(
                    ("intro_loop", i as u64),
                    cue,
                    pbd_app::audio::Where::At(eye),
                    db,
                    1.0,
                );
            }
            while let Some(&(at, cue, db)) = intro.shots.get(intro.next_shot) {
                if at > t {
                    break;
                }
                // a one-shot fires as the clock passes it, never long after
                if t - at < 0.5 {
                    sfx.play_with(cue, pbd_app::audio::Where::At(eye), db, 1.0);
                }
                intro.next_shot += 1;
            }
        }
    }
    let (beam, len, white) = match intro.camp.as_ref() {
        Some(camp) if t < VOYAGE_AT && intro.driving() => {
            let f = shots::frame(camp, t);
            (f.beam.0, f.beam.1, f.flash)
        }
        _ => (0.0, 0.0, 0.0),
    };
    for (mut transform, mut shown) in &mut beams {
        let want = if beam > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
        transform.translation = Vec3::new(0.0, -0.7 - len as f32 / 2.0, 0.0);
        transform.scale = Vec3::new(1.0, len.max(0.01) as f32, 1.0);
    }
    for mut light in &mut belly {
        // M41's belly: 1.5 as the saucer comes, 3.2 with the beam
        light.intensity = 4_000_000.0 * beam as f32;
    }
    for mut colour in &mut flash {
        colour.0 = Color::WHITE.with_alpha(white as f32);
    }
}
