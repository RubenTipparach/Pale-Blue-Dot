//! The intro cutscene in the engine (`intro-cutscene` design 23d to k):
//! Asleep, The beam and Aboard (`intro_shots`), then the voyage through
//! Aubade, played in the game's own frames, with the aliens' lines, the
//! music and the effects (`intro_talk`).
//!
//! - **The timeline** is one [`IntroCutscene`] resource, the only writer of
//!   the camera while it plays. `Screen::Cutscene` holds every input through
//!   `MenuOpen`; Space held skips it, and Escape opens the pause menu over
//!   it, paused (design 59).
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
//! A new world plays it as its opening, after the loading screen (design
//! 59); an older world that has not played it plays it on its first sleep
//! in a bedroll (`survival_places`); once per world
//! (`WorldSave::intro_played`, marked when it ends). `--intro` plays it at
//! once, and `--cutscene-done` marks it played.

use std::collections::HashMap;
use std::sync::Arc;

use avian3d::prelude::{Position, RigidBody};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use bevy::render::view::screenshot::Screenshot;
use pbd_core::intro::{Start, Voyage};

use super::intro_shots::{self as shots, Camp, Sleeper, VOYAGE_AT};
use super::intro_talk::{self as talk, Line};
use super::menu::Screen;

/// The sleeper's and the aliens' figures, as the townsfolk kit's visitors.
const SLEEPER: u32 = 4_000_000_001;
const ZIB_QUO: [u32; 2] = [4_000_000_002, 4_000_000_003];

/// How long before the cut into the cabin Zib and Quo stand in it, s.
const ALIENS_EARLY_S: f64 = 1.0;

/// Frames the pipeline cache must stay quiet before the voyage plays (the
/// loading screen's own count).
const QUIET_FRAMES: u32 = 15;

/// The fewest warm frames: the sweep along the route and a few still ones.
const MIN_WARM_FRAMES: u32 = 30;

/// The longest the black hold may last before it plays anyway, frames:
/// a minute and a half at 60 fps, for every world built ahead (design 27;
/// Metropoline's city is laid first).
const WARM_CAP_FRAMES: u32 = 5_400;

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
    if t <= VOYAGE_AT + voyage {
        return Some(t);
    }
    // then the shots after the voyage: the dish, its shot, the vortex's eras, the morning
    let swept =
        ((voyage - CLIMB_HOLDS_S[CLIMB_HOLDS_S.len() - 1]) / SWEEP_STEP_S).ceil() as u32 + 1;
    let q = VOYAGE_AT + voyage;
    let later = [
        q + 9.0,
        q + 14.5,
        q + shots::QUESTION_S + 2.0,
        q + shots::QUESTION_S + 9.0,
        q + shots::QUESTION_S + 15.0,
        q + shots::QUESTION_S + shots::VORTEX_S + 1.0,
    ];
    let k = (frame - held).saturating_sub(swept) / CLIMB_HOLD_FRAMES;
    later.get(k as usize).copied()
}

/// The saucer's outer ring's turn, rad/s: slow over the camp, fast between
/// the worlds (M41's 0.8 and 6).
const RING_SLOW_RAD_S: f64 = 0.8;
const RING_RAD_S: f64 = 6.0;

/// The fade in from black, s.
const FADE_IN_S: f64 = 1.0;

/// How long Space is held to skip it, s (design 59).
pub const SKIP_HOLD_S: f32 = 1.0;

/// How long the skip hint stays after the last press, then fades, s.
const HINT_STAY_S: f32 = 3.0;
const HINT_FADE_S: f32 = 0.5;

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
    /// The walker at the camp, in the planet's frame, as the save writes it
    /// (design 35): put back when the cutscene ends, whatever its worlds did
    /// to the body while it played.
    walker: Option<pbd_app::walking::RestoredPose>,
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
    /// The morning's clock has been moved on.
    morning: bool,
    /// A sleep started it and the night is on the clock: count it at the end.
    slept: bool,
    /// It was started by a sleep (not `--intro`).
    started_by_sleep: bool,
    /// The camp the opening is shot round.
    camp: Option<Camp>,
    /// The aliens' lines, timed.
    lines: Vec<Line>,
    /// The one-shot effects, timed, and the next to fire.
    shots: Vec<(f64, &'static str, f32)>,
    next_shot: usize,
    /// Where the camera is held, planet frame, once it is parked far out
    /// (`intro_worlds::PARK_M`).
    park: DVec3,
    /// Which world the engine's planet is, and the frame of the one being
    /// visited (design 23t), written by `intro_planet::drive`.
    pub(super) live: super::intro_planet::LiveFrame,
    /// A new world's opening is owed in the open world (design 59): set
    /// when it opens new, cleared when the opening ends or is skipped.
    pub owed: bool,
    /// This run is a new world's opening.
    opening: bool,
    /// Left part way (the title, a load): ended with nothing of its end.
    aborted: bool,
    /// The clock before the cutscene moved it to its night.
    clock_before: Option<pbd_core::daylight::Clock>,
    /// How long Space has been held, s.
    pub hold_s: f32,
    /// Seconds since a key or button was last pressed under it.
    pub idle_s: f32,
}

/// Where the cutscene's camera is this frame, for the worlds' placing.
#[derive(Resource, Default)]
pub struct IntroNow(pub Option<super::intro_worlds::Now>);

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
        self.started_by_sleep = true;
    }

    /// The cutscene's whole length, s.
    fn total(&self) -> f64 {
        self.voyage
            .as_ref()
            .map_or(VOYAGE_AT, |v| talk::After::of(v).end)
    }

    /// The time the camera is at, s into the cutscene: the sweep while
    /// warming.
    pub(super) fn shown_t(&self) -> f64 {
        if self.state != IntroState::Warming {
            return self.t;
        }
        let duration = self.voyage.as_ref().map_or(0.0, |v| v.duration);
        sweep_t(self.warm_frames, duration).unwrap_or(0.0)
    }

    /// The camp the opening is shot round, while it plays.
    pub(super) fn camp(&self) -> Option<&Camp> {
        self.camp.as_ref()
    }

    /// The shots after the voyage at the shown time, if it is past it.
    pub(super) fn after_shot(&self) -> Option<shots::After> {
        let (voyage, camp) = (self.voyage.as_ref()?, self.camp.as_ref()?);
        let question = talk::After::of(voyage).question;
        let t = self.shown_t();
        (t >= question).then(|| shots::after(camp, t - question))
    }

    /// The camp's up, planet frame, while it plays.
    pub(super) fn camp_up(&self) -> Option<DVec3> {
        self.camp.as_ref().map(|c| c.up)
    }

    /// System frame to Tenebris's planet frame at the held clock.
    pub(super) fn home_turn(&self) -> DQuat {
        self.turn
    }

    /// When the question begins and the morning, s into the cutscene.
    pub(super) fn question_and_morning(&self) -> Option<(f64, f64)> {
        let q = talk::After::of(self.voyage.as_ref()?).question;
        Some((q, q + shots::QUESTION_S + shots::VORTEX_S))
    }

    /// The voyage, while the cutscene has one.
    pub fn voyage(&self) -> Option<&Arc<Voyage>> {
        self.voyage.as_ref()
    }

    pub(super) fn driving(&self) -> bool {
        matches!(self.state, IntroState::Warming | IntroState::Playing) && self.voyage.is_some()
    }

    /// It is under a menu (the pause menu and its pages): its clock stands
    /// (design 59).
    pub fn paused(&self, screen: Screen) -> bool {
        self.driving() && screen != Screen::Cutscene
    }

    /// Whether the walker's pose is the cutscene's and not to be saved: while
    /// it drives, and while a new world's opening is owed (design 59).
    pub fn holds_pose(&self) -> bool {
        self.driving() || self.owed
    }

    /// How much of the skip hint shows, 0 to 1: after a press, and while
    /// Space is held.
    pub fn hint_alpha(&self) -> f32 {
        if self.hold_s > 0.0 {
            return 1.0;
        }
        (1.0 - (self.idle_s - HINT_STAY_S) / HINT_FADE_S).clamp(0.0, 1.0)
    }
}

/// The black over the screen while it warms, and the fade in.
#[derive(Component)]
pub struct IntroBlack;

/// The stand-in saucer (step 3 bakes the real one).
#[derive(Component)]
pub struct IntroSaucer;

/// How many days ahead the cutscene looks for its moonlit night
/// (`moonlight` design 8): more than Lantern's month of about nine.
const MOONLIT_SEARCH_DAYS: f32 = 10.0;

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
    (mut materials, mut beam_looks): (
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<super::intro_models::BeamMaterial>>,
    ),
    mut save: Option<ResMut<pbd_app::saves::WorldSave>>,
    assets: Res<AssetServer>,
    kit: Option<Res<pbd_app::ui_kit::UiKit>>,
    mut images: ResMut<Assets<Image>>,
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
    // Asleep at night (design 30): a start with daylight at the camp is
    // moved on to its darkest hour before the voyage is planned round it.
    // A moonlit night (`moonlight` design 8): the hour within the next ten
    // days at which the moons light the camp most with the sun well down
    // (Lantern high and near full), the darkest hour where none would.
    let camp_dir = camp.normalize().as_vec3();
    intro.clock_before = Some(sun.clock);
    let secs = pbd_core::moonlight::to_moonlit_night(
        &aubade.0,
        sun.clock,
        camp_dir,
        camp.length(),
        MOONLIT_SEARCH_DAYS,
    );
    sun.clock.advance(secs);
    info!(
        "INTRO night: the clock on {secs:.0} s to day {} {:.2} at the camp, moonlit",
        sun.clock.day(),
        sun.clock.hour()
    );
    let clock = sun.clock;
    let turn = clock.sky_from_system().as_dquat();
    let start = Start {
        clock,
        camp_up: turn.inverse() * camp.normalize(),
        ground_m: camp.length().max(pbd_core::intro::HOME_RADIUS_M),
        // design 34: the route's low legs over the world's own ground
        home_generator: Some(pbd_app::planet::generator_version()),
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
        f64::from(pbd_app::planet::planet_radius())
            + f64::from(pbd_app::planet::surface_height(p.normalize().as_vec3()))
            - base
    });
    // The camp's own bedroll (when none is laid) and fire pit (design 30).
    let spot = super::intro_camp::spots(&shot_camp, laid.is_some(), |p| {
        f64::from(pbd_app::planet::planet_radius())
            + f64::from(pbd_app::planet::surface_height(p.normalize().as_vec3()))
            - base
    });
    super::intro_camp::spawn(&mut commands, spot, &assets, &mut meshes, &mut materials);
    commands.insert_resource(spot);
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
    // the camera is parked where the voyage first goes past PARK_M from home
    let mut park = camp.normalize() * super::intro_worlds::PARK_M;
    let mut v = 0.0;
    while v < voyage.duration {
        let eye = voyage.view_at(v).eye();
        if eye.sys != 0 || eye.p.length() > super::intro_worlds::PARK_M {
            let p = if eye.sys == 0 {
                eye.p
            } else {
                voyage.to_sys(eye, 0)
            };
            park = turn * (p.normalize() * super::intro_worlds::PARK_M);
            break;
        }
        v += 0.25;
    }
    intro.park = park;
    super::intro_worlds::spawn(
        &mut commands,
        &voyage,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    // the warp between the worlds (design 60)
    super::intro_warp::spawn(
        &mut commands,
        &voyage,
        &mut meshes,
        &mut materials,
        &mut images,
    );
    intro.voyage = Some(Arc::new(voyage));
    intro.turn = turn;
    intro.t = 0.0;
    intro.warm_frames = 0;
    intro.quiet = 0;
    intro.skipped = false;
    intro.aborted = false;
    intro.hold_s = 0.0;
    intro.idle_s = f32::INFINITY;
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
    super::intro_models::spawn_beam(&mut commands, root, &mut meshes, &mut beam_looks);
    // The cabin (design 23i), shown aboard.
    let cabin = commands
        .spawn((
            IntroCabin,
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            Visibility::Hidden,
        ))
        .id();
    super::intro_models::spawn_cabin(&mut commands, cabin, &assets, &mut meshes, &mut materials);
    super::intro_models::spawn_dish(&mut commands, cabin, &assets, &mut meshes, &mut materials);
    // The vortex (design 23n), shown after the dish fires; filled by
    // `intro_vortex::build_vortex` (design 33).
    commands.spawn((
        IntroVortex,
        Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
        Visibility::Hidden,
    ));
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
        spawn_skip_hint(&mut commands, &kit);
    }
}

/// The cabin's root.
#[derive(Component)]
pub struct IntroCabin;

/// The vortex's root.
#[derive(Component)]
pub struct IntroVortex;

/// The hint on the Missions screen after the cutscene.
#[derive(Component)]
pub struct IntroHint;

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
    let walker = walker_pose(world);
    info!(
        "INTRO_SAVED {} roots, the walker {}",
        roots.len(),
        walker.map_or(String::new(), |w| pbd_app::place::Place::of(w.position)
            .line())
    );
    world.resource_mut::<IntroCutscene>().saved = Some(Saved {
        origin_scene: origin + physics,
        roots,
        walker,
    });
}

/// MEASUREMENT (design 59): `PBD_INTRO_PRESS_AT=<s>` counts as a key press
/// as the cutscene's clock passes that time, for stills of the skip hint
/// (a scripted run cannot press keys on this Mac). Unset, nothing.
fn pressed_by_instrument(t: f64, dt: f32) -> bool {
    static AT: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    AT.get_or_init(|| {
        std::env::var("PBD_INTRO_PRESS_AT")
            .ok()
            .and_then(|v| v.trim().parse().ok())
    })
    .is_some_and(|at| {
        let hit = t >= at && t - f64::from(dt) < at;
        if hit {
            info!("INTRO press (measurement) at {t:.2}");
        }
        hit
    })
}

/// The keys under it (design 59): Space held for [`SKIP_HOLD_S`] skips it;
/// any key (but Escape), mouse button or pad button shows the skip hint.
/// Escape is left to the menus, which open the pause menu over it. Before
/// the menus' own systems, after the input's.
pub fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    time: Res<Time>,
    screen: Res<Screen>,
    mut intro: ResMut<IntroCutscene>,
) {
    let live = matches!(intro.state, IntroState::Warming | IntroState::Playing);
    if !live || *screen != Screen::Cutscene {
        // under the pause menu the hint goes, and comes back on a press
        intro.hold_s = 0.0;
        intro.idle_s = f32::INFINITY;
        return;
    }
    let dt = time.delta_secs();
    let pressed = keys.get_just_pressed().any(|k| *k != KeyCode::Escape)
        || mouse.get_just_pressed().next().is_some()
        || pads.iter().any(|p| p.get_just_pressed().next().is_some())
        || pressed_by_instrument(intro.shown_t(), dt);
    intro.idle_s = if pressed { 0.0 } else { intro.idle_s + dt };
    if keys.pressed(KeyCode::Space) {
        intro.hold_s += dt;
        intro.idle_s = 0.0;
        if intro.hold_s >= SKIP_HOLD_S {
            info!("INTRO skip held {:.2} s", intro.hold_s);
            intro.hold_s = 0.0;
            intro.skipped = true;
            intro.state = IntroState::Done;
        }
    } else {
        intro.hold_s = 0.0;
    }
}

/// The skip hint's root.
#[derive(Component)]
pub struct SkipHint;

/// A part of the skip hint that fades with it.
#[derive(Component)]
pub struct SkipHintPart;

/// The skip hint's fill, as long as the hold.
#[derive(Component)]
pub struct SkipHintFill;

/// The hint's words' size, pt: a little under the dialog bar's.
const HINT_PT: f32 = 12.0;

/// The hint's gap from the screen's right and bottom edges, UI units.
const HINT_EDGE: f32 = 8.0;

/// "Hold Space to skip" in a small stone frame in the screen's bottom-right
/// corner (the owner: "Space to skip should be on the corner"), its bar
/// under the words; hidden until a press (design 59). Drawn over the
/// dialog bar where they meet (the owner: "Draw it on top of dialog, don't
/// move dialog position"). Gone with the cutscene's UI.
fn spawn_skip_hint(commands: &mut Commands, kit: &pbd_app::ui_kit::UiKit) {
    use pbd_app::ui_kit::{self as ui, Set};
    let clear = Color::WHITE.with_alpha(0.0);
    let mut frame = kit.nine(Set::Stone, "frame");
    frame.color = clear;
    let mut bar = kit.nine(Set::Stone, "bar");
    bar.color = clear;
    let mut fill = kit.whole(Set::Stone, "fill-progress");
    fill.color = clear;
    commands
        .spawn((
            SkipHint,
            IntroUi,
            Node {
                position_type: PositionType::Absolute,
                right: px(HINT_EDGE),
                bottom: px(HINT_EDGE),
                ..default()
            },
            Visibility::Visible,
            GlobalZIndex(5_150),
        ))
        .with_children(|layer| {
            layer
                .spawn((
                    frame,
                    SkipHintPart,
                    Node {
                        padding: UiRect::axes(px(9), px(6)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Stretch,
                        row_gap: px(3),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(ui::tr("intro.skip_hint").as_str()),
                        TextFont {
                            font_size: HINT_PT,
                            ..default()
                        },
                        TextColor(ui::TEXT.with_alpha(0.0)),
                        TextShadow {
                            offset: Vec2::splat(1.0),
                            color: ui::INK.with_alpha(0.0),
                        },
                        SkipHintPart,
                    ));
                    panel
                        .spawn((
                            bar,
                            SkipHintPart,
                            Node {
                                width: percent(100),
                                height: px(8),
                                padding: UiRect::new(px(4), px(4), px(2), px(3)),
                                ..default()
                            },
                        ))
                        .with_children(|bar| {
                            bar.spawn((
                                fill,
                                SkipHintPart,
                                SkipHintFill,
                                Node {
                                    width: percent(0),
                                    height: percent(100),
                                    ..default()
                                },
                            ));
                        });
                });
        });
}

/// The hint's fade and its fill, from the hold and the last press.
#[allow(clippy::type_complexity)]
pub fn show_skip_hint(
    intro: Res<IntroCutscene>,
    mut parts: Query<
        (
            Option<&mut ImageNode>,
            Option<&mut TextColor>,
            Option<&mut TextShadow>,
        ),
        With<SkipHintPart>,
    >,
    mut fill: Query<&mut Node, With<SkipHintFill>>,
) {
    let alpha = intro.hint_alpha();
    for (image, text, shadow) in &mut parts {
        if let Some(mut image) = image
            && (image.color.alpha() - alpha).abs() > 1e-3
        {
            image.color.set_alpha(alpha);
        }
        if let Some(mut text) = text
            && (text.0.alpha() - alpha).abs() > 1e-3
        {
            text.0.set_alpha(alpha);
        }
        if let Some(mut shadow) = shadow
            && (shadow.color.alpha() - alpha).abs() > 1e-3
        {
            shadow.color.set_alpha(alpha);
        }
    }
    let want = percent((intro.hold_s / SKIP_HOLD_S).clamp(0.0, 1.0) * 100.0);
    for mut node in &mut fill {
        if node.width != want {
            node.width = want;
        }
    }
}

/// Whether the world a run opens may play its opening: not a scripted run
/// (design 59).
#[derive(Resource, Clone, Copy, Default)]
pub struct OpeningAllowed(pub bool);

/// What [`arm_opening`] carries between frames.
#[derive(Default)]
pub struct OpeningSeen {
    /// The world opening it last read.
    serial: Option<u64>,
    /// The title was the front door last frame.
    front: bool,
    /// The opening is to be armed once the player is in the world.
    pending: bool,
}

/// A new world's opening (design 59): a world opened with no saved pose
/// whose intro has not played owes it; it is armed when the player is in
/// the world (not on the title, no load pending), so the loading screen
/// hands straight to its black hold. Before `start`, in its chain.
#[allow(clippy::too_many_arguments)]
pub fn arm_opening(
    allowed: Res<OpeningAllowed>,
    save: Option<Res<pbd_app::saves::WorldSave>>,
    screen: Res<Screen>,
    front: Res<super::menu::FrontDoor>,
    load: Res<super::menu::LoadRequest>,
    mut intro: ResMut<IntroCutscene>,
    mut seen: Local<OpeningSeen>,
) {
    let Some(save) = save else {
        return;
    };
    if seen.serial != Some(save.serial()) {
        seen.serial = Some(save.serial());
        intro.owed = owes_opening(allowed.0, &save);
        seen.pending = intro.owed;
        if intro.owed {
            info!("INTRO_OPENING owed: a new world");
        }
    }
    // in again from the title: owed still, it plays again
    if seen.front && !front.0 {
        seen.pending = intro.owed;
    }
    seen.front = front.0;
    if seen.pending
        && intro.owed
        && *screen == Screen::Playing
        && !front.0
        && load.0.is_none()
        && intro.can_start()
        && !intro.armed
    {
        seen.pending = false;
        intro.armed = true;
        intro.opening = true;
        info!("INTRO_OPENING plays");
    }
}

/// Whether a world just opened owes the opening: a new one (no pose saved)
/// that has not played it, in a run that plays it.
pub fn owes_opening(allowed: bool, save: &pbd_app::saves::WorldSave) -> bool {
    allowed && save.slot().is_some() && save.pose.is_none() && !save.intro_played()
}

/// Left part way (design 59): the title, or a load from the worlds page,
/// while it was paused under the menu. It ends as a skip does, abandoned.
pub fn abandon(screen: Res<Screen>, mut intro: ResMut<IntroCutscene>) {
    if intro.driving()
        && !matches!(
            *screen,
            Screen::Cutscene | Screen::Pause | Screen::Settings | Screen::Saves
        )
    {
        info!("INTRO abandoned at {:.2} s ({:?})", intro.t, *screen);
        intro.aborted = true;
        intro.state = IntroState::Done;
    }
}

/// Over the black hold, the flash, the dialog bar and the hint.
const MENU_OVER_Z: i32 = 6_000;

/// The pause menu's pages over the cutscene's own layers while it is paused
/// under them, and back to their own height after (design 59).
pub fn raise_menus(
    screen: Res<Screen>,
    intro: Res<IntroCutscene>,
    mut panels: Query<(Entity, &mut GlobalZIndex), With<super::menu::Panel>>,
    mut raised: Local<HashMap<Entity, i32>>,
) {
    let over = intro.paused(*screen);
    for (entity, mut z) in &mut panels {
        if over {
            if let std::collections::hash_map::Entry::Vacant(slot) = raised.entry(entity) {
                slot.insert(z.0);
                z.0 = MENU_OVER_Z;
            }
        } else if let Some(was) = raised.remove(&entity) {
            z.0 = was;
        }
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
    live: Option<Res<super::intro_planet::LivePlanet>>,
    screen: Res<Screen>,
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
            // every world on the route built ahead (design 27)
            let built = live.as_ref().is_none_or(|l| l.ready);
            let warm = maps && swept && built && intro.quiet >= QUIET_FRAMES;
            if (warm && intro.warm_frames >= MIN_WARM_FRAMES)
                || intro.warm_frames >= WARM_CAP_FRAMES
            {
                if !warm {
                    warn!(
                        "INTRO warm-up capped: maps {maps}, worlds built {built}, {} pipelines waiting",
                        watch.waiting()
                    );
                }
                info!("INTRO_WARMED frames={}", intro.warm_frames);
                info!("INTRO_PLAY frame={frame}");
                intro.state = IntroState::Playing;
                intro.t = jump_start();
            }
        }
        IntroState::Playing => {
            // the clock waits on a world not yet in place (design 23t), and
            // stands under the pause menu (design 59)
            if !live.as_ref().is_some_and(|l| l.hold) && !intro.paused(*screen) {
                intro.t += time.delta_secs_f64();
            }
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

/// MEASUREMENT (`intro-cutscene` 23p): `PBD_INTRO_FROM=<s>` starts the
/// cutscene's clock at `s` instead of 0, so a capture of a late shot does not
/// play the whole of it first. Changes nothing drawn but where it starts.
fn jump_start() -> f64 {
    std::env::var("PBD_INTRO_FROM")
        .ok()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s >= 0.0)
        .unwrap_or(0.0)
}

/// MEASUREMENT (`intro-cutscene` design 57): `PBD_CABIN_ORBIT=<degrees>[,<x>,<z>]`
/// moves the aboard shot's camera round a point of the cabin's console
/// (its middle unless given, cabin frame), so it can be looked at close up
/// from the side and at its ends. Changes nothing drawn but where the
/// camera is.
fn cabin_orbit() -> Option<(f64, f64, f64)> {
    static ON: std::sync::OnceLock<Option<(f64, f64, f64)>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let spec = std::env::var("PBD_CABIN_ORBIT").ok()?;
        let v: Vec<f64> = spec
            .split(',')
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .filter(|d| d.is_finite())
            .collect();
        match v.as_slice() {
            [d] => Some((*d, 0.0, -3.6)),
            [d, x, z] => Some((*d, *x, *z)),
            _ => None,
        }
    })
}

/// MEASUREMENT (`intro-cutscene` 23p): `PBD_INTRO_SHOTS=<dir>,<s>,<s>...`
/// saves a screenshot as the cutscene's clock passes each time, as
/// `<dir>/intro-<s>.png`, with an `INTRO_SHOT` line. Changes nothing drawn.
pub fn timed_shots(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    time: Res<Time>,
    mut plan: Local<Option<(std::path::PathBuf, Vec<f64>)>>,
    mut after_end: Local<Option<f64>>,
) {
    let (dir, times) = plan.get_or_insert_with(|| {
        let spec = std::env::var("PBD_INTRO_SHOTS").unwrap_or_default();
        let mut parts = spec.split(',');
        let dir = std::path::PathBuf::from(parts.next().unwrap_or("").trim());
        let mut times: Vec<f64> = parts.filter_map(|s| s.trim().parse().ok()).collect();
        times.sort_by(f64::total_cmp);
        times.reverse();
        let _ = std::fs::create_dir_all(&dir);
        (dir, times)
    });
    // past its end the clock runs on, so the picker and the hint after it are shot too
    let now = match intro.state {
        IntroState::Playing => {
            *after_end = None;
            intro.t
        }
        IntroState::Done => {
            let end = after_end.get_or_insert(intro.t);
            *end += time.delta_secs_f64();
            *end
        }
        _ => return,
    };
    while let Some(&at) = times.last() {
        if now < at {
            break;
        }
        times.pop();
        let path = dir.join(format!("intro-{at:.1}.png"));
        info!("INTRO_SHOT {at:.1} at {now:.2}");
        commands.spawn(Screenshot::primary_window()).observe(
            move |event: On<bevy::render::view::screenshot::ScreenshotCaptured>| {
                if let Ok(image) = event.image.clone().try_into_dynamic() {
                    let _ = image.to_rgb8().save(&path);
                }
            },
        );
    }
}

/// Done or skipped: the screen back to play, the clock running again, the
/// cutscene's own things gone, and the roots and render origin put back as
/// they were, so the camera returns to the walker in the frame it left.
/// The walker's place in the planet's frame and its view, as a save writes
/// them (`world-frames`: never local).
fn walker_pose(world: &mut World) -> Option<pbd_app::walking::RestoredPose> {
    let (heading, pitch) = world
        .get_resource::<pbd_app::walking::WalkingState>()?
        .view();
    let origin = pbd_app::sim_origin::origin_of(world);
    let mut walkers = world.query_filtered::<&Position, With<pbd_app::walking::Walker>>();
    let local = walkers.iter(world).next()?.0;
    Some(pbd_app::walking::RestoredPose {
        position: origin.query_point(local),
        heading,
        pitch,
    })
}

/// The walker put back at the camp when the cutscene ends (design 35, the
/// owner: a world saved just after it reloaded with the walker 4.8 km up):
/// while it played, the live planet was each far world in turn, and the
/// walker's body was pushed out onto that world's ground (Metropoline's
/// 9,600 m radius is 4,800 m over home's). Its place is written to the
/// save at once, so a quit straight after keeps the camp.
fn put_walker_back(world: &mut World, pose: pbd_app::walking::RestoredPose) {
    if world
        .get_resource::<pbd_app::walking::WalkingState>()
        .is_none()
    {
        return;
    }
    pbd_app::walking::restore(world, pose);
    let selected = world
        .get_resource::<pbd_app::hotbar::Hotbar>()
        .map_or(0, |h| h.selected());
    let seconds = world
        .get_resource::<pbd_app::sky::Sun>()
        .map_or(f64::NAN, |s| s.clock.seconds);
    if let Some(mut save) = world.get_resource_mut::<pbd_app::saves::WorldSave>() {
        save.snapshot(
            pbd_app::saves::Pose {
                position: pose.position,
                heading: pose.heading,
                pitch: pose.pitch,
                selected,
            },
            seconds,
        );
    }
    info!(
        "INTRO_WALKER back at the camp {}",
        pbd_app::place::Place::of(pose.position).line()
    );
}

pub fn finish(world: &mut World) {
    let done = world
        .get_resource::<IntroCutscene>()
        .is_some_and(|i| i.state == IntroState::Done && (i.voyage.is_some() || i.saved.is_some()));
    if !done {
        return;
    }
    let (skipped, clock_ran, saved, t, slept, camp) = {
        let mut intro = world.resource_mut::<IntroCutscene>();
        let camp = intro.camp.map(|c| c.up);
        intro.voyage = None;
        let aborted = std::mem::take(&mut intro.aborted);
        let opening = std::mem::take(&mut intro.opening);
        let marks = !aborted && (opening || intro.started_by_sleep);
        // a new world's opening ends at the morning too, skipped or not (design 59)
        let to_morning = (!aborted && opening && !intro.morning).then_some(0.0);
        let slept = intro.after_sleep.take().filter(|_| !aborted);
        // counted for the missions whether its night went on the clock in the morning or now
        let counted = !aborted
            && (slept.is_some() || std::mem::take(&mut intro.slept) && intro.started_by_sleep);
        intro.slept = false;
        intro.morning = false;
        intro.started_by_sleep = false;
        if !aborted && opening {
            intro.owed = false;
        }
        let before = intro.clock_before.take().filter(|_| aborted);
        (
            (intro.skipped, aborted, marks),
            intro.clock_ran,
            intro.saved.take(),
            intro.t,
            (slept.or(to_morning), counted, before),
            camp,
        )
    };
    let ((skipped, aborted, marks), (slept, counted, before)) = (skipped, slept);
    if aborted {
        info!("INTRO_ABANDONED at {t:.2} s");
    } else if skipped {
        info!("INTRO_SKIPPED at {t:.2} s");
    } else {
        info!("INTRO_DONE at {t:.2} s");
    }
    // Played once it ends or is skipped; left part way, it plays again.
    if marks && let Some(mut save) = world.get_resource_mut::<pbd_app::saves::WorldSave>() {
        save.mark_intro_played();
    }
    // Left for the title or a load, the screen is theirs.
    if !aborted {
        *world.resource_mut::<Screen>() = Screen::Playing;
    }
    if let Some(mut sun) = world.get_resource_mut::<pbd_app::sky::Sun>() {
        if clock_ran {
            sun.running = true;
        }
        // Left part way: the clock as it was before the cutscene's night.
        if let Some(before) = before {
            sun.clock = before;
        }
        // The night slept through under it, to the camp's first light (design 23p).
        if let Some(secs) = slept {
            let secs = camp.and_then(|c| first_light(sun.clock, c)).unwrap_or(secs);
            sun.clock.advance(secs);
            info!("SLEPT under the intro to {:.2}", sun.clock.hour());
        }
    }
    if counted {
        // the Missions screen shows the hint when it next opens (the picker)
        spawn_hint(world);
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
    // the sky's sun and the bodies, shown again; the key light the game's
    super::intro_worlds::restore_light(world);
    world.resource_mut::<IntroNow>().0 = None;
    let mut shown = world.query_filtered::<&mut Visibility, Or<(
        With<super::scene::SystemBody>,
        With<pbd_app::sky::SunDisc>,
    )>>();
    for mut v in shown.iter_mut(world) {
        *v = Visibility::Inherited;
    }
    let mut ours = world.query_filtered::<Entity, Or<(
        With<IntroBlack>,
        With<IntroSaucer>,
        With<IntroCabin>,
        With<IntroVortex>,
        With<IntroFlash>,
        With<IntroUi>,
        With<super::intro_worlds::WorldsUi>,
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
    if let Some(pose) = saved.walker {
        put_walker_back(world, pose);
    }
}

/// How high over the camp's horizon the sun stands at the cutscene's
/// morning, degrees (design 23p: first light, a few degrees up, so the
/// morning shot is daylight).
const FIRST_LIGHT_DEG: f32 = 8.0;

/// Seconds from `clock` to the first light at the camp (`up`, planet frame).
fn first_light(clock: pbd_core::daylight::Clock, up: DVec3) -> Option<f32> {
    clock.to_first_light(up.as_vec3(), FIRST_LIGHT_DEG)
}

/// The hint over the Missions screen after the cutscene (M41 version 22):
/// shown while the screen is open, gone when it closes.
fn spawn_hint(world: &mut World) {
    let Some(kit) = world.get_resource::<pbd_app::ui_kit::UiKit>() else {
        return;
    };
    let text = pbd_app::ui_kit::tr("intro.hint");
    let rows = talk::wrap(kit, text.as_str(), 420);
    world
        .spawn((
            IntroHint,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(0.0),
                right: Val::Percent(0.0),
                bottom: Val::Px(18.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            },
            GlobalZIndex(5_200),
            Visibility::Hidden,
        ))
        .with_children(|col| {
            for row in rows {
                col.spawn(
                    pbd_app::ui_kit::KitText::new(
                        pbd_app::ui_kit::Localized::verbatim(row),
                        pbd_app::ui_kit::TITLE,
                    )
                    .shadow(pbd_app::ui_kit::INK),
                );
            }
        });
}

/// Show the hint while the Missions screen is open; once it has been seen
/// and the screen closes, it goes.
pub fn hint(
    mut commands: Commands,
    screen: Res<Screen>,
    mut hints: Query<(Entity, &mut Visibility), With<IntroHint>>,
) {
    for (entity, mut shown) in &mut hints {
        let open = *screen == Screen::Missions;
        if open && *shown != Visibility::Inherited {
            *shown = Visibility::Inherited;
        } else if !open && *shown == Visibility::Inherited {
            commands.entity(entity).despawn();
        }
    }
}

/// A planet-frame point in render space: less the physics frame's origin
/// and the render origin, in f64 before the cast (as `scene::move_bodies`).
pub fn render_of(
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
    (
        With<Camera3d>,
        Without<IntroSaucer>,
        Without<IntroCabin>,
        Without<IntroVortex>,
    ),
>;
type Saucers<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (
        With<IntroSaucer>,
        Without<Camera3d>,
        Without<IntroCabin>,
        Without<IntroVortex>,
    ),
>;
type Cabins<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Visibility,
        Has<IntroVortex>,
    ),
    (
        Or<(With<IntroCabin>, With<IntroVortex>)>,
        Without<Camera3d>,
        Without<IntroSaucer>,
    ),
>;

/// The camera, the saucer and the cabin where the shot has them, planet
/// frame: the opening's round the camp, then the voyage's, carried from the
/// system frame by the sky's turn.
#[allow(clippy::too_many_arguments)]
fn place(
    intro: &IntroCutscene,
    physics: &pbd_app::PhysicsFrame,
    render: &pbd_app::planet::PlanetRenderFrame,
    cameras: &mut Cameras,
    saucers: &mut Saucers,
    cabins: &mut Cabins,
    now: &mut IntroNow,
) {
    now.0 = None;
    if !intro.driving() {
        return;
    }
    let (Some(voyage), Some(camp)) = (intro.voyage.as_ref(), intro.camp.as_ref()) else {
        return;
    };
    let t = intro.shown_t();
    let question = talk::After::of(voyage).question;
    let mut in_vortex = false;
    // the saucer's render place when it is worked out from the camera (parked)
    let mut saucer_render: Option<Vec3> = None;
    let (eye, look, saucer, cabin) = if t < VOYAGE_AT {
        let f = shots::frame(camp, t);
        match (f.cabin, cabin_orbit()) {
            (true, Some((deg, x, z))) => {
                let (eye, look) = shots::console_orbit(camp, deg, x, z);
                (eye, look, f.saucer, f.cabin)
            }
            _ => (f.eye, f.look, f.saucer, f.cabin),
        }
    } else if t >= question {
        match shots::after(camp, t - question) {
            shots::After::Question { eye, look, .. } => (eye, look, None, true),
            shots::After::Vortex { eye, look, .. } => {
                in_vortex = true;
                (eye, look, None, false)
            }
            shots::After::Morning {
                eye, look, saucer, ..
            } => (eye, look, saucer.map(|s| (s, camp.turn())), false),
            shots::After::Done => {
                let f = shots::frame(camp, 0.0);
                (f.eye, f.look, None, false)
            }
        }
    } else if let Some((f, v)) = intro
        .live
        .visit
        .map(|f| (f, t - VOYAGE_AT))
        .filter(|(f, v)| f.holds(voyage.view_at(*v).eye(), *v))
    {
        // Visiting a world the engine's planet is (design 23t): the camera and
        // the saucer in its frame, everything else drawn round the camera.
        let view = voyage.view_at(v);
        let (ship, attitude) = voyage.saucer_at(v);
        let at = view.eye();
        let eye = f.planet(at.p);
        now.0 = Some(super::intro_worlds::Now {
            parked: true,
            visit: Some(f.landing),
            cam: at,
            cam_render: render_of(eye, physics, render),
            cam_rot: (f.turn * view.look).as_quat(),
            turn: f.turn,
            v,
        });
        (
            eye,
            f.turn * view.look,
            Some((f.planet(voyage.to_sys(ship, f.sys)), f.turn * attitude)),
            false,
        )
    } else {
        let v = t - VOYAGE_AT;
        let view = voyage.view_at(v);
        let (ship, attitude) = voyage.saucer_at(v);
        let at = view.eye();
        // Tenebris drawn by the engine only while its planet is Tenebris's
        let parked = at.sys != 0 || at.p.length() > super::intro_worlds::PARK_M || !intro.live.home;
        // Parked far out: the camera held still, the saucer drawn from its exact
        // offset to the camera; otherwise both from their planet-frame places.
        let eye = if parked {
            intro.park
        } else {
            intro.turn * at.p
        };
        let cam_render = render_of(eye, physics, render);
        if parked {
            saucer_render = Some(cam_render - (intro.turn * view.eye_from_ship).as_vec3());
        }
        now.0 = Some(super::intro_worlds::Now {
            parked,
            visit: None,
            cam: at,
            cam_render,
            cam_rot: (intro.turn * view.look).as_quat(),
            turn: intro.turn,
            v,
        });
        (
            eye,
            intro.turn * view.look,
            Some((intro.turn * ship.p, intro.turn * attitude)),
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
            transform.translation = saucer_render.unwrap_or_else(|| render_of(at, physics, render));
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
    for (mut transform, mut shown, is_vortex) in cabins.iter_mut() {
        let (at, on) = if is_vortex {
            (shots::VORTEX, in_vortex)
        } else {
            (shots::CABIN, cabin)
        };
        transform.translation = render_of(camp.at(at), physics, render);
        transform.rotation = camp.turn().as_quat();
        let want = if on {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
}

/// `intro-cutscene` design 41: the camera's route two seconds ahead, body-
/// local, while it visits a world the engine's planet is, so the fine set is
/// laid where the camera is going rather than where it was (the pass over
/// Sequoia falls 6 km in 4 s). Empty everywhere else.
pub fn publish_lookahead(
    intro: Res<IntroCutscene>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    time: Res<Time>,
    mut ahead: ResMut<pbd_app::planet::LodLookahead>,
) {
    let route = (|| {
        if !intro.driving() {
            return None;
        }
        let voyage = intro.voyage.as_ref()?;
        let f = intro.live.visit?;
        let v = intro.shown_t() - VOYAGE_AT;
        if v < 0.0 || !f.holds(voyage.view_at(v).eye(), v) {
            return None;
        }
        let mut route = Vec::with_capacity(8);
        for k in 1..=8 {
            let dt = 0.25 * f64::from(k);
            let at = voyage.view_at(v + dt).eye();
            if !f.holds(at, v + dt) {
                break;
            }
            let p = f.planet(at.p) - physics.0.origin - render.origin - render.center;
            route.push((dt as f32, p.as_vec3()));
        }
        Some(route)
    })()
    .unwrap_or_default();
    if route.is_empty() && ahead.route.is_empty() {
        return;
    }
    ahead.route = route;
    ahead.written_s = time.elapsed_secs();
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
    mut now: ResMut<IntroNow>,
) {
    place(
        &intro,
        &physics,
        &render,
        &mut cameras,
        &mut saucers,
        &mut cabins,
        &mut now,
    );
}

/// The saucer's hull's radius at scale one, m (`saucer.glb`'s widest).
const SAUCER_HULL_M: f32 = 4.52;

/// Tell the traffic where the saucer is, so every ship makes way for it
/// (design 52 round 2, the owner: "clipping through space ship"). After
/// `settle`, before `traffic::sync`.
pub fn keep_clear(
    intro: Res<IntroCutscene>,
    saucers: Query<&Transform, With<IntroSaucer>>,
    mut keep: ResMut<pbd_app::traffic::KeepClear>,
) {
    keep.0.clear();
    if !intro.driving() {
        return;
    }
    for t in &saucers {
        keep.0
            .push((t.translation, SAUCER_HULL_M * t.scale.max_element()));
    }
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
    mut now: ResMut<IntroNow>,
) {
    place(
        &intro,
        &physics,
        &render,
        &mut cameras,
        &mut saucers,
        &mut cabins,
        &mut now,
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
        (Some(_), Some(Sleeper::Lifted { feet, forward, lie })) => {
            let me = look.as_deref().map(|l| l.0);
            let id = pbd_app::townsfolk::player_id(SLEEPER);
            folk.visit(SLEEPER, feet, forward, false, me, 0);
            // swung from lying to upright about the middle (design 44)
            folk.rest(
                id,
                feet,
                forward,
                pbd_app::townsfolk::Posture::Tip {
                    lie: lie as f32,
                    top_m: 0.06,
                },
            );
            folk.set_expression(id, pbd_core::townsfolk::face::Expression::Surprised, 0.5);
            was.0 = true;
        }
        _ => {
            let morning = matches!(
                intro.after_shot().filter(|_| on),
                Some(shots::After::Morning { .. })
            );
            if !morning && std::mem::take(&mut was.0) {
                folk.unvisit(SLEEPER);
            }
        }
    }
    // The aliens, aboard.
    let after = intro.after_shot().filter(|_| on);
    let question = match after {
        Some(shots::After::Question { dish, .. }) => Some(dish),
        _ => None,
    };
    // The sleeper again in the morning, up by the bedroll.
    if let (Some(camp), Some(shots::After::Morning { .. })) = (camp, after) {
        let me = look.as_deref().map(|l| l.0);
        let feet = camp.pillow + camp.lying * 1.6;
        folk.visit(SLEEPER, feet, -camp.lying, false, me, 0);
        let id = pbd_app::townsfolk::player_id(SLEEPER);
        folk.set_expression(id, pbd_core::townsfolk::face::Expression::Thinking, 0.5);
        was.0 = true;
    }
    // Quo down the beam to Sequoia's river bank and back (design 17), stood on Sequoia
    let pee = intro
        .voyage
        .as_ref()
        .filter(|_| on && t >= VOYAGE_AT)
        .and_then(|v| super::intro_worlds::pee_at(v, t - VOYAGE_AT).map(|p| (v.clone(), p)))
        .filter(|(_, (pu, _, _))| *pu > 0.02 && *pu < 0.9);
    if let Some((voyage, (_, h, _))) = pee.as_ref() {
        let w = &voyage.landings[0];
        let q = voyage.spot;
        // in Sequoia's own frame while the engine's planet is Sequoia
        let visit = intro.live.visit.filter(|f| f.landing == 0);
        let (to_planet, turn): (Box<dyn Fn(DVec3) -> DVec3>, DQuat) = match visit {
            Some(f) => (Box::new(move |p| f.planet(p)), f.turn),
            None => (Box::new(|p| intro.turn * p), intro.turn),
        };
        let feet = to_planet(w.kit_point(q.x, q.y + h, q.z));
        let k = h / (voyage.pee_over_m - 2.0);
        let a = std::f64::consts::PI + k * 3.0;
        let forward = turn * (w.t * a.sin() + w.z * a.cos());
        folk.visit(
            ZIB_QUO[1],
            feet,
            forward,
            false,
            Some(pbd_core::townsfolk::look::alien(1)),
            0,
        );
        folk.stand_on(ZIB_QUO[1], to_planet(w.center));
        let id = pbd_app::townsfolk::player_id(ZIB_QUO[1]);
        folk.set_expression(id, pbd_core::townsfolk::face::Expression::Happy, 0.5);
        was.1 = true;
    }
    // Zib and Quo stand in the cabin from a second before the cut into it,
    // under the beam's white, and are shown whole at once (design 30), so
    // they are there on its first frame.
    let before_question = intro.voyage.as_ref().is_some_and(|v| {
        let q = talk::After::of(v).question;
        (q - ALIENS_EARLY_S..q).contains(&t)
    });
    let before_cut = (shots::ABOARD_AT - ALIENS_EARLY_S..VOYAGE_AT).contains(&t) || before_question;
    let aboard = frame.is_some_and(|f| f.cabin) || question.is_some() || before_cut;
    if let (Some(camp), true) = (camp, aboard) {
        for who in ZIB_QUO {
            folk.show_now(who);
        }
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
            let face = if question.is_some_and(|d| d.charge > 0.0) {
                pbd_core::townsfolk::face::Expression::Surprised
            } else if i == 0 {
                pbd_core::townsfolk::face::Expression::Happy
            } else {
                pbd_core::townsfolk::face::Expression::Thinking
            };
            folk.set_expression(id, face, 0.5);
            folk.set_talking(id, speaking == Some(i));
        }
        was.1 = true;
        was.2 = speaking;
    } else if pee.is_none() && std::mem::take(&mut was.1) {
        for who in ZIB_QUO {
            folk.unvisit(who);
        }
    }
}

/// The question: the dish dropping, aiming, charging and firing; and the
/// morning's clock (design 23m). The vortex is `intro_vortex`'s.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn stage_after(
    mut intro: ResMut<IntroCutscene>,
    mut sun: ResMut<pbd_app::sky::Sun>,
    mut dish: Query<(&mut Transform, &mut Visibility), With<super::intro_models::DishRoot>>,
    mut rings: Query<
        (
            &super::intro_models::DishRing,
            &mut Transform,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<super::intro_models::DishRoot>,
    >,
    hatch: Query<&MeshMaterial3d<StandardMaterial>, With<super::intro_models::DishHatch>>,
    mut shot: Query<
        (&mut Transform, &mut Visibility),
        (
            With<super::intro_models::DishShot>,
            Without<super::intro_models::DishRoot>,
            Without<super::intro_models::DishRing>,
        ),
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let after = intro.after_shot().filter(|_| intro.driving());
    // the dish
    let question = match after {
        Some(shots::After::Question { dish, .. }) => Some(dish),
        _ => None,
    };
    let d = question.unwrap_or(shots::Dish {
        at: DVec3::new(0.0, 6.6, -0.55),
        aim: DVec3::NEG_Y,
        charge: 0.0,
        fire: 0.0,
        hatch: 0.0,
        shown: false,
    });
    for (mut transform, mut shown) in &mut dish {
        transform.translation = d.at.as_vec3();
        transform.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, d.aim.as_vec3());
        let want = if d.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
    for (ring, mut transform, material) in &mut rings {
        let u = ((d.charge * 3.0 + ring.0 as f64 / 3.0) % 1.0) as f32;
        let size = 0.75 + (0.08 - 0.75) * u;
        // M41's: from 0.10 m under the dish's origin up to its bowl as they close in
        transform.translation = Vec3::new(0.0, -0.102 + 0.09 * u, 0.0);
        // M41's rings: 1 m round at their widest, the dish's 0.6 scale on
        transform.scale = Vec3::splat(size * 1.2);
        let alpha = if d.charge > 0.0 { 0.9 * (1.0 - u) } else { 0.0 };
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = m.base_color.with_alpha(alpha);
        }
    }
    for material in &hatch {
        let alpha = (d.hatch * 0.8) as f32;
        if let Some(m) = materials.get(&material.0)
            && (m.base_color.alpha() - alpha).abs() > 0.01
            && let Some(m) = materials.get_mut(&material.0)
        {
            m.base_color = m.base_color.with_alpha(alpha);
        }
    }
    for (mut transform, mut shown) in &mut shot {
        let on = d.fire > 0.0;
        if on {
            let from = d.at + d.aim * 0.34;
            // to just short of the eyes, so the shot is seen coming
            let to = DVec3::new(0.0, 1.5, 1.0);
            let mid = (from + to) / 2.0;
            let wide = 1.0 + d.fire * 1.5;
            transform.translation = mid.as_vec3();
            transform.rotation =
                Quat::from_rotation_arc(Vec3::Y, (to - from).normalize().as_vec3());
            transform.scale = Vec3::new(wide as f32, from.distance(to) as f32, wide as f32);
        }
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
    // the morning: the night slept through, put on the clock as it comes
    if intro.state == IntroState::Playing
        && matches!(after, Some(shots::After::Morning { .. }))
        && !intro.morning
    {
        intro.morning = true;
        // the night ends at the camp's first light (design 23p), so the morning is lit
        let fallback = intro.after_sleep.take();
        let secs = intro
            .camp
            .as_ref()
            .and_then(|c| first_light(sun.clock, c.up))
            .or(fallback)
            .unwrap_or(0.0);
        intro.slept = true;
        sun.clock.advance(secs);
        info!("INTRO morning: the clock on to {:.2}", sun.clock.hour());
    }
}

/// How high over Tenebris's sea the saucer is still drawn lit as the
/// terrain is, m: the camp's shots, the beam, the lift-off and the morning
/// all stand well under it, and the field's sun ends at the receiver's own
/// horizon, which a few hundred metres up is still the true one.
const SAUCER_NEAR_M: f64 = 600.0;

/// The light the far saucer keeps in Tenebris's full shadow: none of the
/// sun reaches the umbra, and the scene's sun (unshadowed, 15,000 lux, from
/// under the horizon at night) would wash its underside white at the
/// night's exposure. Its glow maps stay lit.
const SAUCER_SHADED_FLOOR: f32 = 0.0;

/// How long the saucer's near and far copies take to cross-fade, s
/// (design 53): linear in time through the field's screen-door mask.
pub const SAUCER_SWAP_S: f64 = 1.5;

/// The time constant the far saucer's sun share and, in the voyage, the key
/// light's direction and colour ease with, s (design 53): a step in what
/// they should be becomes a ramp of about four of these.
pub const SAUCER_EASE_S: f64 = 0.4;

/// A cutscene-clock step longer than this, s, or backward, is a jump (the
/// warm-up's sweep, `PBD_INTRO_FROM`): what eases is set, not eased.
const EASE_JUMP_S: f64 = 0.25;

/// The far copy's share of the saucer's pixels, moved `dt` s toward the far
/// copy (1) or the near (0): linear, `SAUCER_SWAP_S` either way.
pub fn swap_share(share: f64, far: bool, dt: f64) -> f64 {
    let step = dt.max(0.0) / SAUCER_SWAP_S;
    if far {
        (share + step).min(1.0)
    } else {
        (share - step).max(0.0)
    }
}

/// The share of the way an eased value goes toward its target in `dt` s.
pub fn ease_share(dt: f64) -> f64 {
    1.0 - (-dt.max(0.0) / SAUCER_EASE_S).exp()
}

/// The cutscene-clock step since `was`, `None` where it is a jump.
fn eased_step(was: f64, t: f64) -> Option<f64> {
    let dt = t - was;
    (0.0..=EASE_JUMP_S).contains(&dt).then_some(dt)
}

/// What the saucer's light carries from frame to frame (design 53).
#[derive(Default)]
pub struct SaucerLight {
    /// The cutscene's time it was last set at.
    t: f64,
    /// The far copy's share of the pixels, 0 (near) to 1 (far).
    far: f64,
    /// The far copy's sun share, per channel, eased.
    rgb: [f64; 3],
    /// What the logs last said: the tenth of the share, the copy wanted.
    said: (Option<i8>, Option<bool>),
    on: bool,
}

/// The saucer's light (design 23l, 23u, 53). Low over Tenebris it is the
/// [`super::intro_models::SaucerNear`] copy, lit as the terrain is (the
/// terrain's sun with its shadows, the sky's fill, the light field and its
/// lamps, the belly's among them); out in space the
/// [`super::intro_models::SaucerFar`] copy, lit by the scene's sun and
/// taking the share of it the planet leaves it, its lamp over the hull with
/// it. Either way its glowing lamps, rim and portholes stay lit. One copy
/// gives way to the other over [`SAUCER_SWAP_S`] through the field's
/// screen-door cross-fade, and the far copy's share of the sun eases
/// ([`SAUCER_EASE_S`]): nothing about its light changes in one frame.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn shade_saucer(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    sun: Res<pbd_app::sky::Sun>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    saucers: Query<&Transform, With<IntroSaucer>>,
    far_parts: Query<
        (
            Entity,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&MeshMaterial3d<pbd_app::field_light::FieldLitMaterial>>,
            Option<&pbd_app::field_light::CrossFaded>,
        ),
        With<super::intro_models::SaucerPart>,
    >,
    mut lamps: Query<&mut PointLight, With<super::intro_models::HullLamp>>,
    mut groups: ParamSet<(
        Query<&mut Visibility, With<super::intro_models::SaucerNear>>,
        Query<&mut Visibility, With<super::intro_models::SaucerFar>>,
    )>,
    now: Res<IntroNow>,
    (mut materials, mut lit_materials): (
        ResMut<Assets<StandardMaterial>>,
        ResMut<Assets<pbd_app::field_light::FieldLitMaterial>>,
    ),
    mut state: Local<SaucerLight>,
    (key, cameras): (
        Query<&DirectionalLight, With<super::scene::SunLight>>,
        Query<(&Camera, Option<&bevy::camera::Exposure>), With<Camera3d>>,
    ),
) {
    if !intro.driving() {
        state.on = false;
        return;
    }
    let Some(at) = saucers.iter().next() else {
        return;
    };
    let t = intro.shown_t();
    let step = eased_step(state.t, t).filter(|_| state.on);
    state.t = t;
    // The saucer's planet-frame place, from its render place in f64.
    let p = at.translation.as_dvec3() - render.center;
    let over = p.length() - f64::from(pbd_app::planet::planet_radius());
    let away = now.0.is_some_and(|n| n.parked && n.visit.is_none());
    let near = !away && over < SAUCER_NEAR_M;
    if state.said.1 != Some(near) {
        state.said.1 = Some(near);
        info!(
            "INTRO_SAUCER_LIGHT t={t:.1} {} ({over:.0} m over the sea)",
            if near { "as the terrain" } else { "by the sun" }
        );
    }
    // the far copy's share of the pixels, in time (design 53)
    state.far = match step {
        Some(dt) => swap_share(state.far, !near, dt),
        None => f64::from(u8::from(!near)),
    };
    let share = state.far as f32;
    let shown = |on: bool| {
        if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    };
    for mut v in &mut groups.p0() {
        v.set_if_neq(shown(share < 1.0));
    }
    for mut v in &mut groups.p1() {
        v.set_if_neq(shown(share > 0.0));
    }
    // The far copy drawn over the near one through the screen-door mask,
    // its share of the pixels; the near one whole under it (the far one's
    // depth bias wins where it draws). The near copy's own mask was not
    // used: through it the near hull drew nothing at all.
    let coming = pbd_app::field_light::CrossFaded::Coming(share);
    for (entity, _, _, had) in &far_parts {
        if had != Some(&coming) {
            commands.entity(entity).insert(coming);
        }
    }
    // The share of the star it sees: on the voyage from its own place on
    // the route (never the parked camera's), round the camp from where it
    // is drawn, planet frame.
    let on_voyage = intro
        .voyage
        .as_ref()
        .filter(|v| t >= VOYAGE_AT && t < talk::After::of(v).question);
    // Per channel, past the world and its air (design 31): the same rule
    // the near copy's rows take (`field_light::see_the_sun`), so the two
    // agree where one gives way to the other.
    let want = match on_voyage {
        Some(voyage) => voyage.sun_on_saucer_rgb(t - VOYAGE_AT),
        None => {
            let star = sun.clock.sky_from_system().as_dquat()
                * pbd_core::system::System::star_from_home(sun.clock);
            let radius = f64::from(pbd_app::planet::planet_radius());
            let air = (!pbd_app::sky::airless()).then(|| {
                pbd_core::eclipse::Air::of_shell(radius, f64::from(pbd_app::sky::shell_share()))
            });
            let d = (star - p).length();
            pbd_core::eclipse::sun_seen(
                p,
                radius,
                air.as_ref(),
                (star - p) / d.max(1.0),
                (pbd_core::system::STAR_RADIUS_M / d.max(pbd_core::system::STAR_RADIUS_M)).asin(),
            )
        }
    }
    .map(|c| c.clamp(0.0, 1.0));
    // eased, never stepped (design 53)
    state.rgb = match step {
        Some(dt) => {
            let k = ease_share(dt);
            std::array::from_fn(|c| state.rgb[c] + (want[c] - state.rgb[c]) * k)
        }
        None => want,
    };
    state.on = true;
    let rgb = state.rgb.map(|c| c as f32);
    let lit = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let tenth = (lit * 10.0).round() as i8;
    if state.said.0 != Some(tenth) {
        state.said.0 = Some(tenth);
        info!("INTRO_SHADE t={t:.1} sun on the saucer {lit:.2}");
    }
    // Lit as the near copy is (design 31): Bevy gives a face `albedo / pi`
    // of the key light's lux times the camera's exposure, the terrain
    // `albedo` times `SUN_NOW`; so the far copy's colour takes the ratio,
    // and the two agree where one gives way to the other (it was some four
    // times as bright, and the saucer jumped to full sun at 600 m). The lux
    // is this frame's: the key light is eased before this runs.
    let lux = key.iter().next().map_or(15_000.0, |l| l.illuminance);
    let exposure = cameras
        .iter()
        .find(|(c, _)| c.is_active)
        .and_then(|(_, e)| e.copied())
        .unwrap_or_default()
        .exposure();
    let to_terrain = std::f32::consts::PI / (lux * exposure).max(1e-6);
    // The star above the air, as the near copy's rows take it
    // (`field_lit.wgsl`: `SUN_NOW / SUN_NORM` times what it sees).
    let norm = pbd_core::sky_light::sun_norm();
    let k: [f32; 3] = std::array::from_fn(|c| {
        rgb[c].max(SAUCER_SHADED_FLOOR) * pbd_core::sky_light::SUN_NOW[c] / norm[c] * to_terrain
    });
    // the sun's specular goes with it: a black hull under an unshadowed
    // sun still shines
    let reflectance = (0.5 * lit * to_terrain).min(0.5);
    let set = |m: &mut StandardMaterial| {
        m.base_color = Color::linear_rgb(k[0], k[1], k[2]);
        m.reflectance = reflectance;
    };
    let differs = |m: &StandardMaterial| {
        let was = m.base_color.to_linear();
        (was.red - k[0]).abs() > 0.004
            || (was.green - k[1]).abs() > 0.004
            || (was.blue - k[2]).abs() > 0.004
    };
    for (_, standard, field_lit, _) in &far_parts {
        // field-lit once the field takes it (design 53): its base is drawn
        if let Some(handle) = field_lit {
            if lit_materials
                .get(&handle.0)
                .is_some_and(|m| differs(&m.base))
                && let Some(m) = lit_materials.get_mut(&handle.0)
            {
                set(&mut m.base);
            }
        } else if let Some(handle) = standard
            && materials.get(&handle.0).is_some_and(differs)
            && let Some(m) = materials.get_mut(&handle.0)
        {
            set(m);
        }
    }
    for mut lamp in &mut lamps {
        // in the terrain's units too, as the hull it lights
        let want = 600_000.0 * lit * to_terrain;
        if (lamp.intensity - want).abs() > 1.0 {
            lamp.intensity = want;
        }
    }
}

/// What the key light's ease carries from frame to frame (design 53).
pub struct KeyEase {
    t: f64,
    /// The direction toward the light (render space) and its colour as last
    /// written, to tell a new target from the eased value left standing.
    wrote: Option<(Vec3, LinearRgba)>,
    /// The target and the eased value, the direction in the system frame:
    /// a visit's edge turns the render frame under it, not the light.
    target: (Vec3, LinearRgba),
    now: (Vec3, LinearRgba),
}

/// `from` turned toward `to` by `share` of the angle between them (an
/// antiparallel pair turns about a fixed perpendicular).
pub fn turn_toward(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let (from, to) = (from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y));
    let arc = Quat::from_rotation_arc(from, to);
    (Quat::IDENTITY.slerp(arc, share.clamp(0.0, 1.0)) * from).normalize_or(to)
}

/// The key light's direction and colour, eased while the voyage places the
/// camera (design 53): whatever the cutscene sets it to (the star from the
/// parked camera, the visited world's sun, the next system's star) is the
/// target it turns and tints toward with [`SAUCER_EASE_S`], so a visit's
/// edge or a change of system is never a step on the saucer. It eases in
/// the system frame, so the render frame's own turn at a visit's edge
/// carries it as it carries everything else. Its lux is
/// left as set: the far saucer's colour cancels it, and the cabin's seal is
/// a cut. After every writer, before the transforms propagate; outside the
/// voyage it is left as set.
pub fn ease_key_light(
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    mut key: Query<(&mut Transform, &mut DirectionalLight), With<super::scene::SunLight>>,
    mut state: Local<Option<KeyEase>>,
) {
    let Some((mut transform, mut light)) = key.iter_mut().next() else {
        return;
    };
    let Some(turn) = now
        .0
        .as_ref()
        .filter(|_| intro.driving())
        .map(|n| n.turn.as_quat())
    else {
        *state = None;
        return;
    };
    let t = intro.shown_t();
    let read = (
        transform.translation.normalize_or(Vec3::Y),
        light.color.to_linear(),
    );
    // Parked (far out, or visiting), the star from the camera, worked out
    // here: the sky clock is set for a visited world a frame after its visit
    // begins, so the sky's sun is a frame stale at the edge. Near home, the
    // sky's sun as `follow_sun` set it.
    let star = now
        .0
        .as_ref()
        .filter(|n| n.parked)
        .zip(intro.voyage())
        .and_then(|(n, voyage)| super::intro_worlds::key_star(voyage, n))
        .map(|(toward, _)| toward.as_vec3());
    let in_system = (star.unwrap_or(turn.inverse() * read.0), read.1);
    let Some(ease) = state.as_mut() else {
        *state = Some(KeyEase {
            t,
            wrote: None,
            target: in_system,
            now: in_system,
        });
        return;
    };
    let step = eased_step(ease.t, t);
    ease.t = t;
    // a value other than the one eased last frame is a new target
    if star.is_some() || ease.wrote.is_none_or(|w| w.0 != read.0) {
        ease.target.0 = in_system.0;
    }
    if ease.wrote.is_none_or(|w| w.1 != read.1) {
        ease.target.1 = in_system.1;
    }
    match step {
        Some(dt) => {
            let k = ease_share(dt) as f32;
            ease.now.0 = turn_toward(ease.now.0, ease.target.0, k);
            ease.now.1 = ease.now.1.mix(&ease.target.1, k);
        }
        // a jump of the clock: set
        None => ease.now = ease.target,
    }
    *transform =
        Transform::from_translation(turn * ease.now.0 * 10_000.0).looking_at(Vec3::ZERO, Vec3::Y);
    light.color = Color::from(ease.now.1);
    ease.wrote = Some((
        transform.translation.normalize_or(Vec3::Y),
        light.color.to_linear(),
    ));
}

/// The star's disc as the live world sees it (design 31): a far system's
/// star while its world is the engine's planet, Aubade's otherwise.
pub fn star_disc(
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    disc: Option<ResMut<pbd_app::field_light::StarDisc>>,
) {
    let Some(mut disc) = disc else {
        return;
    };
    let want = intro
        .voyage
        .as_ref()
        .filter(|_| intro.driving())
        .zip(now.0.as_ref().and_then(|n| n.visit))
        .and_then(|(voyage, k)| {
            let landing = voyage.landings.get(k)?;
            let star = voyage.bodies.get(landing.star)?;
            let d = (star.center - landing.center).length();
            Some((star.radius / d.max(star.radius)).asin())
        });
    if disc.0 != want {
        disc.0 = want;
    }
}

/// The cutscene's lights in the light field (`carried_light::NearLights`,
/// as a talk's light): the saucer's belly on the camp and the sleeper, and
/// the cabin's lamps on the aliens, so they are lit as the ground is
/// (CLAUDE.md, "Everything in the world is lit as the terrain is").
pub fn lights(
    intro: Res<IntroCutscene>,
    spot: Option<Res<super::intro_camp::IntroCampSpot>>,
    mut near: ResMut<pbd_app::carried_light::NearLights>,
) {
    let Some(camp) = intro.camp.as_ref().filter(|_| intro.driving()) else {
        return;
    };
    let t = intro.shown_t();
    // the camp's fire, while it burns (design 30), first: the opening's
    // night is lit by it
    if let Some(spot) = spot.as_deref()
        && t < VOYAGE_AT
        && !shots::frame(camp, t).cabin
        && let Some(fire) = super::intro_camp::fire_light(camp, spot, t)
    {
        near.0.push(fire);
    }
    let mint = [0.345_f32, 0.930, 0.630];
    // the cabin's lamps on Zib and Quo (design 30): the walls' own orange,
    // so they match the room's light
    let lamp = super::intro_models::CABIN_WARM;
    // the console's screens, a little, on their backs (design 57)
    let screen = super::intro_models::SCREEN_GLOW;
    let light = |at: DVec3, colour: [f32; 3], power: f64, reach: f32| {
        (
            pbd_core::light::Carried {
                at: camp.at(at).as_vec3(),
                colour: colour.map(|c| c * power as f32 * 0.8),
            },
            reach,
        )
    };
    if let Some(shots::After::Question { dish, .. }) = intro.after_shot() {
        let cabin = shots::CABIN;
        near.0.extend([
            light(cabin + DVec3::new(0.0, 3.2, 0.0), lamp, 1.3, 9.0),
            light(cabin + DVec3::new(4.0, 2.6, 2.0), lamp, 0.7, 5.0),
            light(cabin + super::intro_models::SCREEN_AT, screen, 1.0, 3.5),
            light(cabin + dish.at, mint, 2.5 * dish.charge.max(dish.fire), 5.0),
        ]);
        return;
    }
    if t >= VOYAGE_AT {
        return;
    }
    let f = shots::frame(camp, t);
    if f.cabin {
        let cabin = shots::CABIN;
        near.0.extend([
            light(cabin + DVec3::new(0.0, 3.2, 0.0), lamp, 1.3, 9.0),
            light(cabin + DVec3::new(0.0, 2.4, -2.3), lamp, 1.6, 4.0),
            light(cabin + DVec3::new(4.0, 2.6, 2.0), lamp, 0.7, 5.0),
            light(cabin + super::intro_models::SCREEN_AT, screen, 1.0, 3.5),
        ]);
    } else if let Some((at, _)) = f.saucer {
        let over = (at - camp.origin).dot(camp.up);
        let come = if t < shots::BEAM_AT {
            (1.0 - (over - shots::HOVER.y) / 57.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let beam = f.beam.0.max(come * 0.6);
        let foot = super::intro_models::BEAM_FOOT;
        let foot = [foot.red, foot.green, foot.blue];
        // The sleeper in the light: lit from above by it as they rise (23v).
        if let shots::Sleeper::Lifted { feet, .. } = f.sleeper {
            near.0.push((
                pbd_core::light::Carried {
                    at: (feet + camp.up * 2.1).as_vec3(),
                    colour: foot.map(|c| c * 3.2 * f.beam.0 as f32),
                },
                3.5,
            ));
        }
        near.0
            .push(light(DVec3::new(0.0, 3.0, 0.0), mint, 2.5 * beam, 16.0));
        // the beam's foot lights the camp warm, as its light is there (23v)
        near.0
            .push(light(DVec3::new(0.0, 0.8, 0.0), foot, 1.6 * f.beam.0, 6.0));
        // The well's glow on the hull round the opening, brightest at its rim
        // and fading outward (23v): a light just under the belly.
        let rim = [1.0_f32, 0.97, 0.88];
        near.0.push((
            pbd_core::light::Carried {
                at: (at - camp.up * 1.3).as_vec3(),
                colour: rim.map(|c| c * 1.8 * beam as f32),
            },
            4.5,
        ));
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
    (mut bar, mut name, mut typed, mut rest): (
        Query<
            &mut Visibility,
            (
                With<talk::DialogBar>,
                Without<super::intro_models::SaucerBeam>,
            ),
        >,
        Query<(&mut Text, &mut TextColor), (With<talk::DialogName>, Without<talk::DialogTyped>)>,
        Query<&mut Text, (With<talk::DialogTyped>, Without<talk::DialogName>)>,
        Query<
            (&mut TextSpan, Has<talk::DialogFull>),
            Or<(With<talk::DialogRest>, With<talk::DialogFull>)>,
        >,
    ),
    (mut beams, mut beam_looks): (
        Query<
            (
                &mut Transform,
                &mut Visibility,
                &super::intro_models::BeamBright,
                &MeshMaterial3d<super::intro_models::BeamMaterial>,
                Has<super::intro_models::BeamPool>,
            ),
            Without<talk::DialogBar>,
        >,
        ResMut<Assets<super::intro_models::BeamMaterial>>,
    ),
    mut belly: Query<&mut SpotLight, With<super::intro_models::BellyLight>>,
    mut flash: Query<&mut BackgroundColor, With<IntroFlash>>,
    live: Option<Res<super::intro_planet::LivePlanet>>,
    screen: Res<Screen>,
) {
    // the talk warble is not asked for under the pause menu (design 59)
    let held = live.as_ref().is_some_and(|l| l.hold) || intro.paused(*screen);
    let playing = intro.state == IntroState::Playing;
    let t = intro.shown_t();
    if let Some(music) = music.as_deref_mut() {
        let want = if playing {
            intro
                .voyage
                .as_ref()
                .and_then(|v| talk::music_at(t, &talk::After::of(v)))
        } else {
            None
        };
        if music.want.map(|m| m.name) != want.map(|m| m.name) {
            music.want = want;
        }
    }
    let eye = listener.map_or(Vec3::ZERO, |l| l.eye);
    if let (Some(_kit), Some(sfx)) = (kit.as_deref(), sfx.as_deref_mut()) {
        talk::show(
            &intro.lines,
            playing.then_some(t),
            held,
            &mut shown,
            &mut bar,
            &mut name,
            &mut typed,
            &mut rest,
            sfx,
            eye,
        );
        if playing {
            let after = intro.voyage.as_ref().map(|v| talk::After::of(v));
            let pee = intro.voyage.as_ref().map_or((0.0, 0.0), |v| v.pee);
            let loops = after
                .map(|a| talk::loops_at(t, &a, pee))
                .unwrap_or_default();
            for (i, (cue, db)) in loops.into_iter().enumerate() {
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
    let (beam, len, white) = match (intro.camp.as_ref(), intro.after_shot()) {
        (Some(camp), _) if t < VOYAGE_AT && intro.driving() => {
            let f = shots::frame(camp, t);
            (f.beam.0, f.beam.1, f.flash)
        }
        (_, Some(shots::After::Question { flash, .. }))
        | (_, Some(shots::After::Vortex { flash, .. }))
        | (_, Some(shots::After::Morning { flash, .. }))
            if intro.driving() =>
        {
            (0.0, 0.0, flash)
        }
        // the pee break (design 17): the beam down to the river bank and back
        (_, None)
            if intro.driving()
                && t >= VOYAGE_AT
                && let Some(voyage) = intro.voyage.as_ref()
                && let Some((pu, _, _)) = super::intro_worlds::pee_at(voyage, t - VOYAGE_AT) =>
        {
            let on = (pu / 0.03).min((0.95 - pu) / 0.05).clamp(0.0, 1.0);
            (on * 0.8, voyage.pee_over_m - 0.7, 0.0)
        }
        _ => (0.0, 0.0, 0.0),
    };
    for (mut transform, mut shown, bright, look, pool) in &mut beams {
        let want = if beam > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
        if pool {
            // the pool where it lands, a little over the ground
            transform.translation = Vec3::new(0.0, -0.7 - len as f32 + 0.15, 0.0);
        } else {
            // from inside the well, its source, to the ground (design 23v)
            let top = super::intro_models::BEAM_TOP_Y;
            let whole = (len as f32 + 0.7 + top).max(0.01);
            transform.translation = Vec3::new(0.0, top - whole / 2.0, 0.0);
            transform.scale = Vec3::new(1.0, whole, 1.0);
        }
        // as bright as the beam is on (design 23v)
        let want = bright.0 * beam as f32;
        if beam_looks
            .get(&look.0)
            .is_some_and(|m| (m.params.look.x - want).abs() > 1e-4)
            && let Some(m) = beam_looks.get_mut(&look.0)
        {
            m.params.look.x = want;
        }
    }
    for mut light in &mut belly {
        // M41's belly: 1.5 as the saucer comes, 3.2 with the beam
        light.intensity = 4_000_000.0 * beam as f32;
    }
    for mut colour in &mut flash {
        colour.0 = Color::WHITE.with_alpha(white as f32);
    }
}

/// The turn the star field takes while the cutscene places the camera
/// (design 39): the one everything round the camera is turned by,
/// `Now::turn`, the visited world's frame during a visit and the sky's
/// otherwise, so a star stands at its system direction from the camera
/// whichever frame the camera is placed in.
pub fn star_turn(now: &super::intro_worlds::Now) -> Quat {
    now.turn.as_quat()
}

/// Turn the star field as the cutscene's camera is turned, after it is
/// placed this frame (`scene::turn_stars` turns it by the sky clock, which
/// is right for play and over home, and wrong in a visited world's frame:
/// the snap at every visit's edge, design 39).
pub fn turn_stars(now: Res<IntroNow>, mut stars: Query<&mut Transform, With<super::scene::Stars>>) {
    let Some(now) = now.0.as_ref() else {
        return;
    };
    for mut transform in &mut stars {
        transform.rotation = star_turn(now);
    }
}

#[cfg(test)]
mod tests {
    use super::super::intro_worlds::Now;
    use super::*;
    use pbd_core::intro::{Place, looking};

    fn now(turn: DQuat, look: DQuat, visit: Option<usize>) -> Now {
        Now {
            parked: true,
            visit,
            cam: Place {
                sys: 0,
                p: DVec3::new(0.0, 9e6, 0.0),
            },
            cam_render: Vec3::ZERO,
            cam_rot: (turn * look).as_quat(),
            turn,
            v: 0.0,
        }
    }

    /// A star's direction as the camera sees it, with the field turned by
    /// `field`.
    fn seen(now: &Now, field: Quat, star: Vec3) -> Vec3 {
        now.cam_rot.inverse() * (field * star)
    }

    /// The camera is placed in a visited world's frame and then in home's
    /// as the visit ends (`intro::place`), the same route look on both
    /// sides. With the field turned by the cutscene's turn a star does not
    /// move on screen across the edge; turned by the sky's alone (the old
    /// way) it jumps by the angle between the two frames.
    #[test]
    fn the_stars_hold_still_across_a_visit_edge() {
        let home = DQuat::from_euler(EulerRot::YXZ, 0.4, -0.2, 0.1);
        let world = DQuat::from_euler(EulerRot::YXZ, 2.1, 0.9, -0.6);
        let look = looking(DVec3::new(0.3, -0.5, -1.0), DVec3::Y);
        let (inside, outside) = (now(world, look, Some(3)), now(home, look, None));
        let stars = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(0.6, -0.48, 0.64)];
        for star in stars {
            let (a, b) = (
                seen(&inside, star_turn(&inside), star),
                seen(&outside, star_turn(&outside), star),
            );
            assert!(
                a.angle_between(b).to_degrees() < 0.01,
                "a star moves {:.3} degrees on screen at the edge",
                a.angle_between(b).to_degrees()
            );
        }
        // the old field, the sky's turn (home's) on both sides, jumps
        let sky = home.as_quat();
        let jump = seen(&inside, sky, Vec3::X).angle_between(seen(&outside, sky, Vec3::X));
        assert!(jump.to_degrees() > 10.0, "the old way jumps {jump}");
    }

    /// The copies cross-fade linearly in time over `SAUCER_SWAP_S`, either
    /// way, and never step: at 60 fps no frame moves the share by more than
    /// a frame's worth (design 53).
    #[test]
    fn the_saucer_copies_cross_fade_over_the_swap_time() {
        let dt = 1.0 / 60.0;
        for far in [true, false] {
            let mut share = if far { 0.0 } else { 1.0 };
            let mut frames = 0;
            while share != f64::from(u8::from(far)) {
                let next = swap_share(share, far, dt);
                assert!((next - share).abs() <= dt / SAUCER_SWAP_S + 1e-12);
                share = next;
                frames += 1;
                assert!(frames < 1000);
            }
            let took = f64::from(frames) * dt;
            assert!(
                (took - SAUCER_SWAP_S).abs() <= dt,
                "took {took} s, not {SAUCER_SWAP_S}"
            );
        }
    }

    /// An eased value (the far copy's sun share) given a step in its target,
    /// the umbra's edge or a change of world, moves at most a frame's share
    /// of the step, has come 95% of the way in four time constants, and
    /// gets there; a jump of the cutscene's clock sets it instead.
    #[test]
    fn the_saucer_light_eases_and_never_steps() {
        let dt = 1.0 / 60.0;
        let mut x = 0.0_f64;
        let mut t = 0.0;
        let mut biggest = 0.0_f64;
        while t < 4.0 * SAUCER_EASE_S {
            let next = x + (1.0 - x) * ease_share(dt);
            biggest = biggest.max(next - x);
            x = next;
            t += dt;
        }
        assert!(biggest < 0.05, "a frame moves {biggest} of a full step");
        assert!(x > 0.95, "only {x} of the way after four time constants");
        assert!(ease_share(10.0) > 0.999_999);
        assert!(eased_step(10.0, 10.0 + dt).is_some());
        assert_eq!(eased_step(10.0, 9.0), None);
        assert_eq!(eased_step(10.0, 12.0), None);
    }

    /// The key light's target flipped right round (a change of system, the
    /// next star behind the saucer) is a turn: no frame turns it more than
    /// the ease's share of what is left, and it arrives.
    #[test]
    fn the_key_light_turns_round_and_never_flips() {
        let dt = 1.0 / 60.0_f64;
        let target = Vec3::new(0.2, -0.3, 0.93).normalize();
        let mut dir = -target;
        let mut biggest = 0.0_f32;
        for _ in 0..240 {
            let next = turn_toward(dir, target, ease_share(dt) as f32);
            biggest = biggest.max(next.angle_between(dir).to_degrees());
            dir = next;
        }
        let k = ease_share(dt) as f32;
        assert!(
            biggest <= 180.0 * k + 0.01,
            "a frame turns it {biggest} degrees"
        );
        assert!(
            dir.angle_between(target).to_degrees() < 0.5,
            "it does not arrive"
        );
        // a small change is a small turn
        let a = Vec3::X;
        let b = Quat::from_rotation_y(0.1) * a;
        let half = turn_toward(a, b, 0.5);
        assert!((half.angle_between(a) - 0.05).abs() < 1e-4);
    }

    // --- design 59: the opening, hold Space to skip, Esc pauses ---

    use super::super::menu::{self, FrontDoor, LoadRequest};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const STEP_S: f32 = 0.1;

    fn test_voyage() -> Voyage {
        Voyage::new(
            &pbd_core::system::System::shipped(),
            Start {
                clock: pbd_core::daylight::Clock::at(0, 22.0),
                camp_up: DVec3::new(0.2, 0.9, 0.1).normalize(),
                ground_m: 4_860.0,
                home_generator: None,
            },
        )
    }

    /// The cutscene playing, its keys read and its clock run as the game
    /// does (`input` and the menus' Escape in `PreUpdate`, `advance` in
    /// `Update`), a tenth of a second a frame.
    fn cutscene_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<pbd_app::loading::PipelineWatch>()
            .insert_resource(Screen::Cutscene)
            .insert_resource(FrontDoor(false))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                STEP_S,
            )));
        let intro = IntroCutscene {
            voyage: Some(Arc::new(test_voyage())),
            state: IntroState::Playing,
            idle_s: f32::INFINITY,
            ..default()
        };
        app.insert_resource(intro)
            .add_systems(PreUpdate, (input, menu::toggle).chain())
            .add_systems(Update, advance);
        // the first frame's step is nought: past it
        app.update();
        app
    }

    /// One frame with `held` keys down (pressed this frame if they were not).
    fn frame(app: &mut App, held: &[KeyCode]) {
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            let down: Vec<KeyCode> = keys.get_pressed().copied().collect();
            for k in down {
                if !held.contains(&k) {
                    keys.release(k);
                }
            }
            for &k in held {
                keys.press(k);
            }
        }
        app.update();
    }

    fn intro(app: &App) -> &IntroCutscene {
        app.world().resource::<IntroCutscene>()
    }

    /// Space held for the hold time skips; a tap does not, and shows the
    /// hint with its fill, which empties on release.
    #[test]
    fn holding_space_skips_and_a_tap_does_not() {
        let mut app = cutscene_app();
        assert_eq!(intro(&app).hint_alpha(), 0.0, "hidden at first");
        for _ in 0..4 {
            frame(&mut app, &[KeyCode::Space]);
        }
        let i = intro(&app);
        assert_eq!(i.state, IntroState::Playing, "a tap does not skip");
        assert!(i.hold_s > 0.3 && i.hold_s < SKIP_HOLD_S, "{}", i.hold_s);
        assert_eq!(i.hint_alpha(), 1.0, "the hint shows while held");
        frame(&mut app, &[]);
        assert_eq!(intro(&app).hold_s, 0.0, "a release starts it again");
        assert_eq!(intro(&app).state, IntroState::Playing);
        // the hint fades a few seconds after the last press
        for _ in 0..40 {
            frame(&mut app, &[]);
        }
        assert_eq!(intro(&app).hint_alpha(), 0.0, "faded");
        // any other key shows it again, and does not skip
        frame(&mut app, &[KeyCode::KeyW]);
        assert_eq!(intro(&app).hint_alpha(), 1.0);
        frame(&mut app, &[]);
        // held for the hold time: skipped
        let frames = (SKIP_HOLD_S / STEP_S).ceil() as usize + 1;
        for _ in 0..frames {
            frame(&mut app, &[KeyCode::Space]);
        }
        let i = intro(&app);
        assert_eq!(
            i.state,
            IntroState::Done,
            "held for {SKIP_HOLD_S} s, it skips"
        );
        assert!(i.skipped);
    }

    /// Escape opens the pause menu over it and does not skip it; its clock
    /// stands under the menu; Escape (or Resume) goes back to it where it
    /// was, and it plays on.
    #[test]
    fn escape_pauses_and_resume_returns_to_the_cutscene() {
        let mut app = cutscene_app();
        for _ in 0..5 {
            frame(&mut app, &[]);
        }
        let before = intro(&app).t;
        assert!(before > 0.3, "it plays: {before}");
        frame(&mut app, &[KeyCode::Escape]);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Pause);
        assert_eq!(
            intro(&app).state,
            IntroState::Playing,
            "Escape does not skip"
        );
        assert_eq!(intro(&app).hint_alpha(), 0.0, "nor shows the hint");
        frame(&mut app, &[KeyCode::KeyW]);
        assert_eq!(intro(&app).hint_alpha(), 0.0, "not under the menu");
        let paused = intro(&app).t;
        for _ in 0..10 {
            frame(&mut app, &[]);
        }
        assert_eq!(intro(&app).t, paused, "its clock stands under the menu");
        // Space under the menu is the menu's, not a skip
        for _ in 0..15 {
            frame(&mut app, &[KeyCode::Space]);
        }
        assert_eq!(intro(&app).state, IntroState::Playing);
        // Resume goes back to it
        assert_eq!(
            menu::under_cutscene(Screen::Playing, Some(intro(&app))),
            Screen::Cutscene
        );
        // and so does Escape
        frame(&mut app, &[KeyCode::Escape]);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Cutscene);
        // where it was, playing on from that frame
        let back = intro(&app).t - paused;
        assert!((back - f64::from(STEP_S)).abs() < 1e-6, "{back}");
        frame(&mut app, &[]);
        assert!(
            intro(&app).t > paused + f64::from(STEP_S),
            "and it plays on"
        );
        // with no cutscene, back to play is play
        assert_eq!(
            menu::under_cutscene(Screen::Playing, Some(&IntroCutscene::default())),
            Screen::Playing
        );
    }

    fn temporary(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pbd-opening-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn arming_app(save: pbd_app::saves::WorldSave, allowed: bool, front: bool) -> App {
        let mut app = App::new();
        app.insert_resource(save)
            .insert_resource(OpeningAllowed(allowed))
            .insert_resource(if front {
                Screen::Title
            } else {
                Screen::Playing
            })
            .insert_resource(FrontDoor(front))
            .init_resource::<LoadRequest>()
            .init_resource::<IntroCutscene>()
            .add_systems(Update, arm_opening);
        app.update();
        app
    }

    /// A new world arms the opening; a world that has played it, an older
    /// world with a pose, and a scripted run do not; a new world behind the
    /// title waits for the player to go in.
    #[test]
    fn a_new_world_arms_the_opening_and_an_old_one_does_not() {
        use pbd_app::saves::{self, WorldSave};
        let mode = pbd_core::survival::WorldMode::Explorer;
        let root = temporary("arm");
        let new = saves::create_in(&root, "New", 11, mode).unwrap();
        let app = arming_app(WorldSave::open(root.clone(), new.clone()), true, false);
        assert!(
            intro(&app).armed && intro(&app).owed,
            "a new world plays it"
        );
        assert!(
            intro(&app).holds_pose(),
            "and keeps no pose while it is owed"
        );
        // a scripted run does not
        let app = arming_app(WorldSave::open(root.clone(), new.clone()), false, false);
        assert!(!intro(&app).armed && !intro(&app).owed);
        // behind the title it waits; going in arms it
        let mut app = arming_app(WorldSave::open(root.clone(), new.clone()), true, true);
        assert!(!intro(&app).armed && intro(&app).owed, "not on the title");
        app.world_mut().resource_mut::<FrontDoor>().0 = false;
        *app.world_mut().resource_mut::<Screen>() = Screen::Playing;
        app.update();
        assert!(intro(&app).armed, "in from the title");
        // played: not again
        let played = saves::create_in(&root, "Played", 11, mode).unwrap();
        let mut save = WorldSave::open(root.clone(), played.clone());
        save.mark_intro_played();
        save.drain();
        drop(save);
        let app = arming_app(WorldSave::open(root.clone(), played), true, false);
        assert!(!intro(&app).armed && !intro(&app).owed, "played once");
        // an older world, played in but not slept in: its first sleep plays it
        let old = saves::create_in(&root, "Old", 11, mode).unwrap();
        let mut save = WorldSave::open(root.clone(), old.clone());
        save.snapshot(
            pbd_app::saves::Pose {
                position: Vec3::new(0.0, 4_900.0, 0.0),
                heading: Vec3::X,
                pitch: 0.0,
                selected: 0,
            },
            100.0,
        );
        save.drain();
        drop(save);
        let old = saves::list(&root)
            .into_iter()
            .find(|s| s.id == old.id)
            .unwrap();
        let app = arming_app(WorldSave::open(root.clone(), old), true, false);
        assert!(!intro(&app).armed && !intro(&app).owed, "an old world");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Main menu from the pause menu leaves it (design 59): it ends
    /// abandoned, the clock as it was before its night, the screen left at
    /// the title, the world not marked played and the opening still owed.
    #[test]
    fn leaving_for_the_title_abandons_it_unplayed() {
        use pbd_app::saves::{self, WorldSave};
        let root = temporary("abandon");
        let slot =
            saves::create_in(&root, "Left", 11, pbd_core::survival::WorldMode::Explorer).unwrap();
        let before = pbd_core::daylight::Clock::at(0, 9.0);
        let sun = pbd_app::sky::Sun {
            clock: pbd_core::daylight::Clock::at(0, 23.0),
            ..default()
        };
        let mut app = App::new();
        app.insert_resource(WorldSave::open(root.clone(), slot))
            .insert_resource(Screen::Title)
            .insert_resource(sun)
            .init_resource::<IntroNow>()
            .insert_resource(IntroCutscene {
                voyage: Some(Arc::new(test_voyage())),
                state: IntroState::Playing,
                opening: true,
                owed: true,
                clock_before: Some(before),
                ..default()
            })
            .add_systems(Update, (abandon, finish).chain());
        app.update();
        let i = intro(&app);
        assert_eq!(i.state, IntroState::Done);
        assert!(i.voyage.is_none() && i.owed, "over, and still owed");
        assert_eq!(*app.world().resource::<Screen>(), Screen::Title);
        assert!(!app.world().resource::<WorldSave>().intro_played());
        assert_eq!(app.world().resource::<pbd_app::sky::Sun>().clock, before);
        let _ = std::fs::remove_dir_all(&root);
    }
}
