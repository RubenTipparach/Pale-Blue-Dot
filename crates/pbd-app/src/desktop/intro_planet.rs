//! The worlds the intro's saucer comes down to, drawn by the engine's own
//! planet renderer (`intro-cutscene` design 23t): one live planet, switched
//! as the saucer goes.
//!
//! - **One live planet.** The engine draws one detailed planet, at the
//!   origin of the planet frame. While the camera is near a world it visits
//!   (`pbd_core::intro::Voyage::visits`), that world is the engine's planet:
//!   its own generator (`planet_gen::worlds`), its level-7 globe and fine
//!   tiers, its water and its air, with the camera and the saucer placed in
//!   its frame ([`VisitFrame`]). Everything else, Tenebris among them, is
//!   drawn round the camera as the sky draws bodies.
//! - **Built ahead.** The next world's generator is switched in as the
//!   camera leaves the last world, and its globe is built on a thread
//!   during the crossing. If it is not in place by the time the camera
//!   comes near, the cutscene's clock holds ([`LivePlanet::hold`]): no
//!   half-built world is shown.
//! - **Home again.** During the vortex the generator goes back to the
//!   world's own Tenebris version, its towns' ground and roads go back, and
//!   the planet is rebuilt round the camp with the player's edits, so the
//!   morning is exactly the world they slept in.
//! - A world with cities (Metropoline, design 23y) has its towns laid in
//!   memory on a thread from the cutscene's start, never saved; their ground
//!   goes in with its planet's build, the towns near the landing stand while
//!   it is the live planet, and its sites are the night side's far lights.
//! - While the engine's planet is not Tenebris, Tenebris's own things (its
//!   towns, its animals, the camp, the player's body) are hidden and its
//!   bodies with physics are held still, and shown and freed when it is.

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use pbd_app::planet::PreparedPlanet;
use pbd_core::intro::Place;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Instant;

use super::intro::{IntroCutscene, IntroState};
use super::intro_shots::VOYAGE_AT;

const LOOKS_RON: &str = include_str!("../../../../assets/config/world_looks.ron");

/// A world's look (`world_looks.ron`).
#[derive(Clone, Debug, Deserialize)]
struct Look {
    generator: u32,
    /// Its world's later versions that wear the same look (design 23y:
    /// Solaria v3 is v2 with its farms).
    #[serde(default)]
    also: Vec<u32>,
    sheets: (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    ),
    air: bool,
    scatter: (f32, f32, f32, f32),
    rayleigh: f32,
    mie: f32,
    absorption_per_m: (f32, f32, f32),
    deep_color: (f32, f32, f32),
    /// Its shallows' colour and the light's absorption on the way down
    /// (water.ron's fields of the same names; Tenebris's when not named):
    /// Solaria's purple sea (design 23y).
    #[serde(default)]
    shallow_color: Option<(f32, f32, f32)>,
    #[serde(default)]
    downwell_per_m: Option<(f32, f32, f32)>,
    /// The air shell's share of the radius (design 23y); Tenebris's when
    /// not named.
    #[serde(default = "tenebris_shell")]
    shell: f32,
    /// A multiplier on the weather's cloud cover and rain; 1 when not named.
    #[serde(default = "one")]
    cloud_cover: f32,
    /// The rest of the world's air (`intro-cutscene` 23y round 3), each
    /// Tenebris's when not named: the ground's own haze, the sky's light
    /// and the star's tint (RGB multipliers), and a volumetric fog (its
    /// extinction per metre at the ground, its fall-off m, its colour).
    #[serde(default = "one")]
    haze: f32,
    #[serde(default = "ones")]
    sky_light: (f32, f32, f32),
    #[serde(default = "ones")]
    sun: (f32, f32, f32),
    #[serde(default)]
    fog: Option<(f32, f32, (f32, f32, f32))>,
    /// A lit city's glow at night in its air and under its clouds, RGB
    /// (`intro-cutscene` design 52); none when not named.
    #[serde(default)]
    city_air: Option<(f32, f32, f32)>,
}

fn ones() -> (f32, f32, f32) {
    (1.0, 1.0, 1.0)
}

fn tenebris_shell() -> f32 {
    pbd_app::sky::TENEBRIS_SHELL
}

fn one() -> f32 {
    1.0
}

impl Look {
    /// Its water over `water`: absorption and deep colour, and its shallows
    /// and downwelling where it names them.
    fn water(&self, water: &mut pbd_app::config::WaterSettings) {
        let v = |c: (f32, f32, f32)| [c.0, c.1, c.2];
        water.absorption_per_m = v(self.absorption_per_m);
        water.deep_color = v(self.deep_color);
        if let Some(c) = self.shallow_color {
            water.shallow_color = v(c);
        }
        if let Some(c) = self.downwell_per_m {
            water.downwell_per_m = v(c);
        }
    }

    /// Whether the world `generator` makes wears this look.
    fn wears(&self, generator: u32) -> bool {
        self.generator == generator || self.also.contains(&generator)
    }

    /// Its sky as the engine's [`pbd_app::sky::SkyLook`].
    fn sky(&self) -> pbd_app::sky::SkyLook {
        pbd_app::sky::SkyLook {
            air: self.air,
            scatter: Vec4::new(
                self.scatter.0,
                self.scatter.1,
                self.scatter.2,
                self.scatter.3,
            ),
            rayleigh: self.rayleigh,
            mie: self.mie,
            shell: self.shell,
            cloud_cover: self.cloud_cover,
            haze: self.haze,
            sky_light: Vec3::new(self.sky_light.0, self.sky_light.1, self.sky_light.2),
            sun: Vec3::new(self.sun.0, self.sun.1, self.sun.2),
            fog: self.fog.map_or(Vec2::ZERO, |(d, h, _)| Vec2::new(d, h)),
            fog_color: self
                .fog
                .map_or(Vec3::ZERO, |(_, _, c)| Vec3::new(c.0, c.1, c.2)),
            city_air: self
                .city_air
                .map_or(Vec3::ZERO, |c| Vec3::new(c.0, c.1, c.2)),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct Looks {
    worlds: Vec<Look>,
}

fn looks() -> Vec<Look> {
    let looks: Looks = ron::from_str(LOOKS_RON).expect("assets/config/world_looks.ron parses");
    for look in &looks.worlds {
        assert!(
            pbd_core::planet_gen::TerrainConfig::for_generator(look.generator).is_some(),
            "world_looks.ron: generator {} is not carried",
            look.generator
        );
        for g in &look.also {
            assert!(
                pbd_core::planet_gen::TerrainConfig::for_generator(*g).is_some(),
                "world_looks.ron: generator {g} is not carried"
            );
        }
        for sheet in sheets(look) {
            assert!(
                pbd_app::planet::TILESETS.contains(&sheet),
                "world_looks.ron: no sheet {sheet}"
            );
        }
    }
    looks.worlds
}

fn sheets(look: &Look) -> [&str; 8] {
    let s = &look.sheets;
    [&s.0, &s.1, &s.2, &s.3, &s.4, &s.5, &s.6, &s.7]
}

/// The frame of a world the saucer visits, while the engine's planet is it:
/// a place `p` of its system is at `turn * (p - center) + up * lift` in the
/// planet frame (`Landing::planet_frame`).
#[derive(Clone, Copy, Debug)]
pub struct VisitFrame {
    pub landing: usize,
    pub sys: usize,
    pub center: DVec3,
    pub turn: DQuat,
    /// The landing's up in the planet frame, and how far the frame is
    /// lifted along it so the kit's ground is the planet's.
    pub up: DVec3,
    pub lift: f64,
    /// When the camera is near it, s into the voyage.
    pub from: f64,
    pub to: f64,
    /// The pee break's water under Quo's feet, m (design 42): where his
    /// trickle ends and its rings float. Only Sequoia's has one.
    pub pee_drop: f64,
}

impl VisitFrame {
    /// A place of its system in the planet frame.
    pub fn planet(&self, p: DVec3) -> DVec3 {
        self.turn * (p - self.center) + self.up * self.lift
    }

    /// Whether the camera at `eye`, `v` s into the voyage, is drawn in it.
    pub fn holds(&self, eye: Place, v: f64) -> bool {
        eye.sys == self.sys && v >= self.from && v < self.to
    }
}

/// Which world the engine's planet is, as the cutscene's placing reads it.
#[derive(Clone, Copy, Debug)]
pub struct LiveFrame {
    /// The engine's planet is Tenebris, its own.
    pub home: bool,
    /// The world being visited, when the engine's planet is it.
    pub visit: Option<VisitFrame>,
}

impl Default for LiveFrame {
    fn default() -> Self {
        Self {
            home: true,
            visit: None,
        }
    }
}

/// What is put aside while the engine's planet is not Tenebris.
struct Home {
    generator: u32,
    ground: Option<Arc<pbd_core::settlement::ground::Ground>>,
    cleared: Option<Arc<pbd_core::roads::Cleared>>,
    water: pbd_app::config::WaterSettings,
    scatter: pbd_app::config::ScatterSettings,
    /// Tenebris's things hidden, and how they were shown.
    hidden: Vec<(Entity, Visibility)>,
    /// Its bodies with physics, held still.
    frozen: Vec<Entity>,
}

impl LivePlanet {
    /// The frame of landing `k`'s visit, once the route is planned (design
    /// 31 turns its far sphere by it).
    pub fn visit_frame(&self, k: usize) -> Option<VisitFrame> {
        self.frames.get(k).copied()
    }
}

/// The engine's planet through the cutscene (design 23t).
#[derive(Resource, Default)]
pub struct LivePlanet {
    frames: Vec<VisitFrame>,
    leaves_home: f64,
    /// The world the engine's planet is: `None` Tenebris, else a landing.
    installed: Option<usize>,
    /// The world being built, its thread, and when it began.
    job: Option<(
        Option<usize>,
        std::thread::JoinHandle<PreparedPlanet>,
        Instant,
    )>,
    home: Option<Home>,
    /// The next world's rivers worked out ahead of its build, and which.
    warm: Option<(Option<usize>, std::thread::JoinHandle<()>)>,
    looks: Vec<Look>,
    /// The visited cities being laid, by landing, with the landing's frame
    /// moved over a city where one was found.
    city_prep: Vec<(usize, std::thread::JoinHandle<CityPrep>)>,
    /// A city whose ground went in with the build under way: its towns to
    /// stand and its sites, once its planet is in place.
    city_pending: Option<(usize, pbd_app::towns::VisitedTowns)>,
    /// The visited city's towns standing.
    city_shown: Vec<Entity>,
    /// The cutscene's clock waits on a world not yet built.
    pub hold: bool,
    held_since: Option<Instant>,
    /// Every world on the route built ahead in the black hold (design 27),
    /// by world (`None` Tenebris again, for the morning), and the builds
    /// under way.
    kept: Vec<(Option<usize>, PreparedPlanet)>,
    ahead: Vec<(Option<usize>, std::thread::JoinHandle<PreparedPlanet>)>,
    /// The builds waiting their turn (design 28: at most [`AHEAD_AT_ONCE`]
    /// run together), in the route's order: the world, its pin, where.
    ahead_queue: Vec<(
        Option<usize>,
        pbd_app::planet::Pin,
        Vec3,
        pbd_core::edits::Edits,
    )>,
    /// A city laid in the black hold, with its towns' ground.
    cities: Vec<(
        usize,
        pbd_app::towns::VisitedTowns,
        Arc<pbd_core::settlement::ground::Ground>,
    )>,
    ahead_began: Option<Instant>,
    /// A city's towns stood in the black hold, hidden, by landing: shown as
    /// its planet goes in, so their meshes are made and uploaded before play.
    stood: Vec<(usize, Vec<Entity>)>,
    /// Every world is built ahead: the black hold may end.
    pub ready: bool,
}

/// How many worlds the black hold builds at once (design 28). Each build
/// runs on every core, so two keep the cores as busy as five did, and the
/// transient memory of five builds at once (the resident set's peak) is
/// not all in flight together.
const AHEAD_AT_ONCE: usize = 2;

/// Build `target`'s planet on a thread, on every core, under its own pin,
/// whatever the live planet is (design 27).
fn build_ahead(
    pin: pbd_app::planet::Pin,
    near: Vec3,
    columns: pbd_app::config::ColumnSettings,
    scatter: pbd_app::config::ScatterSettings,
    edits: pbd_core::edits::Edits,
    lamps: (pbd_core::daylight::Clock, bool),
    reach: f32,
) -> std::thread::JoinHandle<PreparedPlanet> {
    std::thread::Builder::new()
        .name("intro_ahead".into())
        .spawn(move || {
            let _in = pin.enter();
            let mut planet = PreparedPlanet::build(near, &columns, &scatter, &edits);
            // its lamps as the held clock will have them where it goes in
            planet.light_for(lamps.0, lamps.1);
            // and its GPU image packed, so it goes in without packing it
            planet.pack_gpu(reach);
            planet
        })
        .expect("a world's build ahead")
}

/// The black hold: every world the route visits built and kept, and
/// Tenebris again round the camp (design 27). Each frame it starts what can
/// start (a city's world once its city is laid) and keeps what is done.
fn build_all_ahead(world: &mut World) {
    if world.resource::<LivePlanet>().ready {
        return;
    }
    let Some(voyage) = world.resource::<IntroCutscene>().voyage().cloned() else {
        return;
    };
    let columns = world.resource::<pbd_app::config::ColumnSettings>().clone();
    let scatter = world.resource::<pbd_app::config::ScatterSettings>().clone();
    let lamps = (
        world.resource::<pbd_app::sky::Sun>().clock,
        world.resource::<pbd_app::planet::DuskLamps>().lit,
    );
    let pin_for = |live: &LivePlanet, generator: u32, ground| {
        let look = live.looks.iter().find(|l| l.wears(generator));
        pbd_app::planet::Pin::new(generator, look.map(sheets), ground, None)
            .expect("a carried generator")
    };
    if world.resource::<LivePlanet>().ahead_began.is_none() {
        world.resource_mut::<LivePlanet>().ahead_began = Some(Instant::now());
        // Tenebris round the camp, with the player's edits, its ground and roads
        let generator = pbd_app::planet::generator_version();
        let camp = world
            .resource::<IntroCutscene>()
            .camp_up()
            .unwrap_or(DVec3::Y)
            .as_vec3();
        let edits = world
            .get_resource::<pbd_app::saves::WorldSave>()
            .map(|s| s.edits.clone())
            .unwrap_or_default();
        let home = pbd_app::planet::Pin::new(
            generator,
            None,
            pbd_core::settlement::ground::installed(),
            pbd_core::roads::installed_cleared(),
        )
        .expect("the live generator");
        let home_build = (None, home, camp, edits);
        // each world without a city now; a city's once it is laid
        let starts: Vec<(usize, pbd_app::planet::Pin, Vec3)> = {
            let live = world.resource::<LivePlanet>();
            voyage
                .landings
                .iter()
                .enumerate()
                .filter(|(k, _)| !live.city_prep.iter().any(|(c, _)| c == k))
                .map(|(k, l)| {
                    (
                        k,
                        pin_for(live, l.generator, None),
                        live.frames[k].up.as_vec3(),
                    )
                })
                .collect()
        };
        let mut live = world.resource_mut::<LivePlanet>();
        for (k, pin, near) in starts {
            live.ahead_queue.push((Some(k), pin, near, default()));
        }
        // Tenebris last: it is wanted last, for the morning
        live.ahead_queue.push(home_build);
    }
    // a city laid: its landing moved over it, its world built on its ground
    let laid: Vec<(usize, std::thread::JoinHandle<CityPrep>)> = {
        let mut live = world.resource_mut::<LivePlanet>();
        let (done, waiting) = std::mem::take(&mut live.city_prep)
            .into_iter()
            .partition(|(_, t)| t.is_finished());
        live.city_prep = waiting;
        done
    };
    for (k, thread) in laid {
        let Ok(prep) = thread.join() else {
            continue;
        };
        let generator = voyage.landings[k].generator;
        let cfg = pbd_core::planet_gen::TerrainConfig::for_generator(generator)
            .expect("a carried generator");
        let ground = Arc::new(pbd_core::settlement::ground::Ground::new(
            cfg,
            prep.towns.grounds.clone(),
        ));
        let (pin, near) = {
            let mut live = world.resource_mut::<LivePlanet>();
            if let Some((turn, up, lift)) = prep.moved {
                let f = &mut live.frames[k];
                (f.turn, f.up, f.lift) = (turn, up, lift);
                info!("INTRO_PLANET the run moved over the city");
            }
            (
                pin_for(&live, generator, Some(ground.clone())),
                live.frames[k].up.as_vec3(),
            )
        };
        // its towns stood now, hidden, to be shown as it goes in
        let stood: Vec<Entity> = prep
            .towns
            .laid
            .iter()
            .map(|laid| pbd_app::towns::stand_visit(world, laid))
            .collect();
        for &e in &stood {
            world.entity_mut(e).insert(Visibility::Hidden);
        }
        let mut live = world.resource_mut::<LivePlanet>();
        live.cities.push((k, prep.towns, ground));
        live.stood.push((k, stood));
        // ahead of Tenebris's, which is wanted last
        let at = live
            .ahead_queue
            .iter()
            .position(|q| q.0.is_none())
            .unwrap_or(live.ahead_queue.len());
        live.ahead_queue.insert(at, (Some(k), pin, near, default()));
    }
    // start what may start
    loop {
        let next = {
            let mut live = world.resource_mut::<LivePlanet>();
            if live.ahead.len() >= AHEAD_AT_ONCE || live.ahead_queue.is_empty() {
                break;
            }
            live.ahead_queue.remove(0)
        };
        let (target, pin, near, edits) = next;
        let reach = world
            .get_resource::<pbd_app::config::LightingSettings>()
            .map_or_else(
                || pbd_app::config::LightingSettings::default().reflection_reach_m,
                |l| l.reflection_reach_m,
            );
        let thread = build_ahead(
            pin,
            near,
            columns.clone(),
            scatter.clone(),
            edits,
            lamps,
            reach,
        );
        world
            .resource_mut::<LivePlanet>()
            .ahead
            .push((target, thread));
    }
    // keep what is built
    let done: Vec<(Option<usize>, std::thread::JoinHandle<PreparedPlanet>)> = {
        let mut live = world.resource_mut::<LivePlanet>();
        let (done, running) = std::mem::take(&mut live.ahead)
            .into_iter()
            .partition(|(_, t)| t.is_finished());
        live.ahead = running;
        done
    };
    for (target, thread) in done {
        let planet = match thread.join() {
            Ok(planet) => planet,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let mut live = world.resource_mut::<LivePlanet>();
        let began = live.ahead_began.map_or(0.0, |b| b.elapsed().as_secs_f32());
        info!(
            "INTRO_PLANET built ahead: {} at {began:.2} s, holding {:.0} MB",
            target.map_or("home".to_string(), |k| voyage.landings[k].id.clone()),
            planet.held_bytes() as f64 / 1e6
        );
        live.kept.push((target, planet));
    }
    let mut live = world.resource_mut::<LivePlanet>();
    if live.ahead.is_empty()
        && live.ahead_queue.is_empty()
        && live.city_prep.is_empty()
        && live.kept.len() == voyage.landings.len() + 1
    {
        live.ready = true;
        info!(
            "INTRO_PLANET every world built ahead in {:.2} s",
            live.ahead_began.map_or(0.0, |b| b.elapsed().as_secs_f32())
        );
        pbd_app::planet::release_freed_memory("hold");
    }
}

/// The half width of an ecumenopolis's avenue under the saucer's run, m.
const AVENUE_HALF_M: f32 = 40.0;

/// Plan the visits once the cutscene has its voyage: each world's frame,
/// with its star on the planet frame's sun (the held clock's).
fn plan(live: &mut LivePlanet, intro: &IntroCutscene, sun: DVec3) {
    let Some(voyage) = intro.voyage() else {
        return;
    };
    let began = Instant::now();
    let visits = voyage.visits();
    live.leaves_home = voyage.leaves_home();
    live.frames = voyage
        .landings
        .iter()
        .zip(&visits)
        .enumerate()
        .map(|(k, (l, &(from, to)))| {
            let cfg = pbd_core::planet_gen::TerrainConfig::for_generator(l.generator)
                .expect("a carried generator");
            let spot = (k == 0).then_some(voyage.spot);
            let star = voyage.bodies[l.star].center;
            // design 29 and 42: the pee break at the water's edge, a river's
            // bank or a beach, on the water the game draws; the ground's
            // search only where none fits
            let pee = spot.and_then(|s| l.pee_frame(star, sun, &cfg, s));
            let (turn, lift) = pee
                .or_else(|| far_target_frame(l, star, sun, &cfg))
                .unwrap_or_else(|| l.planet_frame(star, sun, &cfg, spot));
            let at = spot.unwrap_or(DVec3::ZERO);
            let ground = (turn * (l.kit_point(at.x, 0.0, at.z) - l.center))
                .normalize()
                .as_vec3();
            info!(
                "INTRO_PLANET {}: ground {:.1} m at the {}, wet {}, lift {lift:.1}",
                l.id,
                pbd_core::planet_gen::surface_altitude(&cfg, ground),
                if spot.is_some() { "bank" } else { "run" },
                pbd_core::planet_gen::fresh_water_at(&cfg, ground)
            );
            // how far under his feet the trickle meets the water it lands in
            let pee_drop = spot.and_then(|s| pbd_core::intro::pee_drop(l, turn, &cfg, s));
            if let Some(s) = spot {
                let splash = (turn
                    * (l.kit_point(s.x, 0.0, s.z - pbd_core::intro::PEE_SPLASH_M) - l.center))
                    .normalize()
                    .as_vec3();
                info!(
                    "INTRO_PLANET {}: pee break {}, sun {sun:.3}, the water {} under his feet",
                    l.id,
                    match (pee.is_some(), pbd_core::rivers::flood_top(&cfg, splash)) {
                        (false, _) => "on the ground's search (no water's edge)",
                        (true, Some(_)) => "on a river bank",
                        (true, None) => "on a beach",
                    },
                    pee_drop.map_or("none".to_string(), |d| format!("{d:.1} m")),
                );
            }
            VisitFrame {
                landing: k,
                sys: l.sys,
                center: l.center,
                turn,
                up: turn * l.u,
                lift,
                from,
                to,
                pee_drop: pee_drop.unwrap_or(1.0),
            }
        })
        .collect();
    live.looks = looks();
    info!(
        "INTRO_PLANET planned: leaves home at {:.1} s, visits {:?}, in {:.0} ms",
        live.leaves_home,
        live.frames
            .iter()
            .map(|f| (f.from, f.to))
            .collect::<Vec<_>>(),
        began.elapsed().as_secs_f64() * 1e3
    );
}

/// A world's run brought over its sight (design 29): Necromoria's densest
/// ruins, a Solaria farm's hamlet with its aqueduct and windmill. `None` for
/// a world with no sights, or none a turn can reach.
fn far_target_frame(
    l: &pbd_core::intro::Landing,
    star: DVec3,
    sun: DVec3,
    cfg: &pbd_core::planet_gen::TerrainConfig,
) -> Option<(DQuat, f64)> {
    let a = (star - l.center).normalize();
    l.sight_x_m?;
    let m0 = (l.kit_point(l.sight_x_m.unwrap_or(0.0), 0.0, 0.0) - l.center).normalize();
    let b = sun.normalize();
    let reach =
        |d: Vec3| (a.angle_between(m0) - b.angle_between(d.as_dvec3())).abs() <= 30f64.to_radians();
    let targets = pbd_core::intro::run_targets(l.generator, cfg, reach);
    let found = l.planet_frame_at(star, sun, cfg, &targets);
    info!(
        "INTRO_PLANET {}: {} sights, over one {}",
        l.id,
        targets.len(),
        found.is_some()
    );
    found
}

/// The world the engine's planet should be now: Tenebris before the voyage
/// leaves it and from the question on (so it is rebuilt during the vortex),
/// each landing's from the moment the camera leaves the last.
fn wanted(live: &LivePlanet, intro: &IntroCutscene) -> Option<usize> {
    let t = intro.shown_t();
    let (question, _) = intro.question_and_morning()?;
    if t < VOYAGE_AT || t >= question {
        return None;
    }
    let voyage = intro.voyage()?;
    let visits: Vec<(f64, f64)> = live.frames.iter().map(|f| (f.from, f.to)).collect();
    voyage.world_wanted(t - VOYAGE_AT, &visits, live.leaves_home)
}

/// Each frame of the cutscene: start the next world's build when the camera
/// has left the last, put it in place when it is built, hold the clock if it
/// is not in place when the camera comes near, and tell the placing which
/// world the planet is.
pub fn drive(world: &mut World) {
    let Some(intro) = world.get_resource::<IntroCutscene>() else {
        return;
    };
    let playing = intro.state == IntroState::Playing;
    if !intro.driving() {
        // over (or skipped): the world's own planet back, built now if need be
        if world
            .get_resource::<LivePlanet>()
            .is_some_and(|l| l.installed.is_some() || l.job.is_some() || l.home.is_some())
        {
            come_home_now(world);
        }
        // a city stood ahead and never shown (a skip)
        let stood: Vec<Entity> = world
            .get_resource_mut::<LivePlanet>()
            .map(|mut l| std::mem::take(&mut l.stood))
            .unwrap_or_default()
            .into_iter()
            .flat_map(|(_, e)| e)
            .collect();
        for e in stood {
            if let Ok(e) = world.get_entity_mut(e) {
                e.despawn();
            }
        }
        if let Some(mut live) = world.get_resource_mut::<LivePlanet>() {
            *live = LivePlanet::default();
        }
        return;
    }
    if !world.contains_resource::<LivePlanet>() {
        world.init_resource::<LivePlanet>();
    }
    if world.resource::<LivePlanet>().frames.is_empty() {
        let sun = world.resource::<pbd_app::sky::Sun>().direction().as_dvec3();
        world.resource_scope(|world, mut live: Mut<LivePlanet>| {
            plan(&mut live, world.resource::<IntroCutscene>(), sun);
        });
        prepare_cities(world);
    }
    // Every world built ahead, in the black hold (design 27).
    build_all_ahead(world);
    // The black hold sweeps the voyage to compile its pipelines on
    // Tenebris's planet: nothing is switched until it plays.
    if !playing {
        return;
    }
    // a finished build: put it in place
    let done = world
        .resource::<LivePlanet>()
        .job
        .as_ref()
        .is_some_and(|(_, thread, _)| thread.is_finished());
    if done {
        let (target, thread, began) = world
            .resource_mut::<LivePlanet>()
            .job
            .take()
            .expect("a job");
        let planet = match thread.join() {
            Ok(planet) => planet,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        pbd_app::planet::install_prepared(world, planet);
        stand_city(world, target);
        // the set it replaced is dropped with it
        pbd_app::planet::release_freed_memory("switch");
        // its first set is round the landing: no rebuild on every core at once
        {
            let mut refresh = world.resource_mut::<pbd_app::planet::LodRefresh>();
            refresh.unforce();
            refresh.paused = false;
        }
        world.resource_mut::<LivePlanet>().installed = target;
        info!(
            "INTRO_PLANET in place: {} (generator {}) after {:.2} s",
            name(world, target),
            pbd_app::planet::generator_version(),
            began.elapsed().as_secs_f32()
        );
        if target.is_none() {
            restore_home(world);
        }
    }
    let want = wanted(
        world.resource::<LivePlanet>(),
        world.resource::<IntroCutscene>(),
    );
    let (installed, building) = {
        let live = world.resource::<LivePlanet>();
        (live.installed, live.job.as_ref().map(|j| j.0))
    };
    // The next world's drainage map is worked out on a thread before its
    // generator is switched in: the first to ask builds it, and the main
    // thread asking first held frames to 100 ms.
    let warmed = world
        .resource::<LivePlanet>()
        .warm
        .as_ref()
        .is_some_and(|(_, thread)| thread.is_finished());
    if warmed {
        let (target, thread) = world
            .resource_mut::<LivePlanet>()
            .warm
            .take()
            .expect("warm");
        let _ = thread.join();
        if target == want && want != installed {
            begin(world, want);
        }
    } else if building.is_none()
        && world.resource::<LivePlanet>().warm.is_none()
        && want != installed
    {
        let generator = generator_for(world, want);
        let thread = std::thread::Builder::new()
            .name("intro_rivers".into())
            .spawn(move || {
                if let Some(cfg) = pbd_core::planet_gen::TerrainConfig::for_generator(generator)
                    && let Some(rivers) = cfg.rivers
                {
                    pbd_core::rivers::map(&cfg, &rivers);
                }
            })
            .expect("the intro rivers' thread");
        world.resource_mut::<LivePlanet>().warm = Some((want, thread));
    }
    // hold the clock while the camera would come near a world not yet in place
    let t = world.resource::<IntroCutscene>().shown_t();
    let morning = world
        .resource::<IntroCutscene>()
        .question_and_morning()
        .map_or(f64::MAX, |(_, m)| m);
    let hold = {
        let live = world.resource::<LivePlanet>();
        let near = match want {
            Some(k) => live
                .frames
                .get(k)
                .is_some_and(|f| t - VOYAGE_AT >= f.from - 0.25),
            None => t >= morning - 0.25,
        };
        near && live.installed != want
    };
    {
        let mut live = world.resource_mut::<LivePlanet>();
        if hold != live.hold {
            if hold {
                live.held_since = Some(Instant::now());
                info!("INTRO_PLANET hold at t={t:.2}: the next world is not in place");
            } else if let Some(since) = live.held_since.take() {
                info!(
                    "INTRO_PLANET hold released after {:.2} s",
                    since.elapsed().as_secs_f32()
                );
            }
        }
        live.hold = hold;
    }
    // tell the placing which world the planet is
    let frame = {
        let live = world.resource::<LivePlanet>();
        super::intro_planet::LiveFrame {
            home: live.installed.is_none() && live.job.is_none(),
            visit: live
                .installed
                .filter(|_| live.job.is_none())
                .and_then(|k| live.frames.get(k).copied()),
        }
    };
    world.resource_mut::<IntroCutscene>().live = frame;
}

fn name(world: &World, target: Option<usize>) -> String {
    match target {
        None => pbd_core::system::HOME.into(),
        Some(k) => world
            .resource::<IntroCutscene>()
            .voyage()
            .map_or_else(String::new, |v| v.landings[k].id.clone()),
    }
}

/// The generator `target` is drawn by: the world's own Tenebris version for
/// `None`, a landing's own otherwise.
fn generator_for(world: &World, target: Option<usize>) -> u32 {
    match target {
        None => world
            .resource::<LivePlanet>()
            .home
            .as_ref()
            .map_or_else(pbd_app::planet::generator_version, |h| h.generator),
        Some(k) => world
            .resource::<IntroCutscene>()
            .voyage()
            .map_or(pbd_core::terrain::GENERATOR_VERSION, |v| {
                v.landings[k].generator
            }),
    }
}

/// Lay every visited world with cities on a thread of its own, from the
/// cutscene's start: surveyed, laid and cut long before the saucer comes.
fn prepare_cities(world: &mut World) {
    let (Some(rules), Some(assets)) = (
        world.get_resource::<pbd_app::sites::SitesRules>(),
        world.get_resource::<pbd_app::towns::TownAssets>(),
    ) else {
        return;
    };
    let (rules, assets) = (rules.0.clone(), assets.clone());
    let Some(voyage) = world.resource::<IntroCutscene>().voyage() else {
        return;
    };
    let sun = world.resource::<pbd_app::sky::Sun>().direction().as_dvec3();
    let wanted: Vec<(
        usize,
        pbd_core::planet_gen::TerrainConfig,
        VisitFrame,
        _,
        DVec3,
    )> = voyage
        .landings
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let cfg = pbd_core::planet_gen::TerrainConfig::for_generator(l.generator)?;
            cfg.cities?;
            let frame = *world.resource::<LivePlanet>().frames.get(k)?;
            Some((k, cfg, frame, l.clone(), voyage.bodies[l.star].center))
        })
        .collect();
    for (k, cfg, frame, landing, star) in wanted {
        let (rules, assets) = (rules.clone(), assets.clone());
        let thread = std::thread::Builder::new()
            .name("intro_city".into())
            .spawn(move || {
                let mut moved = None;
                let towns = pbd_app::towns::VisitedTowns::prepare(
                    &cfg,
                    &rules,
                    &assets,
                    frame.up.as_vec3(),
                    pbd_app::towns::STAND_M,
                    |sites| {
                        // the run over the city: a town's middle under it
                        let towns: Vec<Vec3> = sites
                            .iter()
                            .filter(|s| {
                                matches!(
                                    s.kind,
                                    pbd_core::sites::SiteKind::Walled
                                        | pbd_core::sites::SiteKind::Village
                                )
                            })
                            .map(|s| s.direction)
                            .collect();
                        let (turn, lift) =
                            landing.planet_frame_over(star, sun, &cfg, &towns, 600.0)?;
                        let up = turn * landing.u;
                        moved = Some((turn, up, lift));
                        Some(up.as_vec3())
                    },
                );
                CityPrep { towns, moved }
            })
            .expect("the intro city's thread");
        world
            .resource_mut::<LivePlanet>()
            .city_prep
            .push((k, thread));
    }
}

/// A visited city laid, and the landing's frame moved over it where one
/// was found: its turn, up and lift.
pub struct CityPrep {
    towns: pbd_app::towns::VisitedTowns,
    moved: Option<(DQuat, DVec3, f64)>,
}

/// Whether `target`'s city, if it has one, is laid: its world is not begun
/// before.
fn city_ready(world: &World, target: Option<usize>) -> bool {
    target.is_none_or(|k| {
        world
            .resource::<LivePlanet>()
            .city_prep
            .iter()
            .filter(|(c, _)| *c == k)
            .all(|(_, thread)| thread.is_finished())
    })
}

/// Take down the visited city's towns and far lights.
fn leave_city(world: &mut World) {
    let shown = std::mem::take(&mut world.resource_mut::<LivePlanet>().city_shown);
    for entity in shown {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    world.resource_mut::<LivePlanet>().city_pending = None;
    if let Some(mut visited) = world.get_resource_mut::<pbd_app::night_lights::VisitedSites>()
        && visited.0.is_some()
    {
        visited.0 = None;
    }
}

/// The city whose ground went in with `target`'s build, stood now its
/// planet is in place.
fn stand_city(world: &mut World, target: Option<usize>) {
    let pending = world.resource_mut::<LivePlanet>().city_pending.take();
    let Some((k, city)) = pending else {
        return;
    };
    if Some(k) != target {
        return;
    }
    // stood in the black hold (design 27), or stood now
    let stood = {
        let mut live = world.resource_mut::<LivePlanet>();
        live.stood
            .iter()
            .position(|(c, _)| *c == k)
            .map(|i| live.stood.remove(i).1)
    };
    let shown: Vec<Entity> = match stood {
        Some(stood) => {
            for &e in &stood {
                if let Ok(mut e) = world.get_entity_mut(e) {
                    e.insert(Visibility::Inherited);
                }
            }
            stood
        }
        None => city
            .laid
            .iter()
            .map(|laid| pbd_app::towns::stand_visit(world, laid))
            .collect(),
    };
    info!("INTRO_PLANET {} towns of the city stand", shown.len());
    world.resource_mut::<LivePlanet>().city_shown = shown;
    if let Some(mut visited) = world.get_resource_mut::<pbd_app::night_lights::VisitedSites>() {
        visited.0 = Some(city.sites.clone());
    }
    // kept for its ground's sake no longer: the ground is installed
    drop(city);
}

/// Switch the generator to `target`'s and build its planet on a thread.
fn begin(world: &mut World, target: Option<usize>) {
    if !city_ready(world, target) {
        // asked again next frame; the clock holds if the camera nears it
        return;
    }
    leave_city(world);
    // A city world's laid city, its landing moved over it, before the
    // landing's up is read for its build.
    let laid = target.and_then(|k| {
        let mut live = world.resource_mut::<LivePlanet>();
        let i = live.cities.iter().position(|(c, _, _)| *c == k)?;
        let (_, towns, ground) = live.cities.remove(i);
        Some((towns, ground))
    });
    let (laid_towns, laid_ground) = match laid {
        Some((towns, ground)) => (Some(towns), Some(ground)),
        None => (None, None),
    };
    let city = if laid_towns.is_some() {
        laid_towns
    } else {
        target.and_then(|k| {
            let prep = {
                let mut live = world.resource_mut::<LivePlanet>();
                live.city_prep
                    .iter()
                    .position(|(c, _)| *c == k)
                    .map(|i| live.city_prep.remove(i))
            };
            let prep = prep.and_then(|(_, thread)| thread.join().ok())?;
            if let Some((turn, up, lift)) = prep.moved {
                let mut live = world.resource_mut::<LivePlanet>();
                let f = &mut live.frames[k];
                (f.turn, f.up, f.lift) = (turn, up, lift);
                info!("INTRO_PLANET the run moved over the city");
            }
            Some(prep.towns)
        })
    };
    let leaving_home = world.resource::<LivePlanet>().installed.is_none()
        && world.resource::<LivePlanet>().home.is_none();
    if leaving_home {
        put_home_aside(world);
    }
    let (generator, near) = match target {
        None => {
            let home = world
                .resource::<LivePlanet>()
                .home
                .as_ref()
                .map(|h| h.generator);
            let up = world
                .resource::<IntroCutscene>()
                .camp_up()
                .unwrap_or(DVec3::Y);
            (
                home.unwrap_or(pbd_core::terrain::GENERATOR_VERSION),
                up.as_vec3(),
            )
        }
        Some(k) => {
            let live = world.resource::<LivePlanet>();
            let l = &world
                .resource::<IntroCutscene>()
                .voyage()
                .expect("a voyage")
                .landings[k];
            (l.generator, live.frames[k].up.as_vec3())
        }
    };
    if let Err(why) = pbd_app::planet::switch_generator(generator) {
        error!("INTRO_PLANET: {why}");
        return;
    }
    // The world's own ground and roads, and its edits, only on Tenebris.
    let edits = if target.is_none() {
        if let Some(home) = world.resource::<LivePlanet>().home.as_ref() {
            pbd_core::settlement::ground::reinstall(home.ground.clone());
            pbd_core::roads::reinstall_cleared(home.cleared.clone());
        }
        world
            .get_resource::<pbd_app::saves::WorldSave>()
            .map(|s| s.edits.clone())
            .unwrap_or_default()
    } else {
        // A world with cities: its towns' ground, laid at the start.
        match (target, city) {
            (Some(k), Some(city)) => {
                match laid_ground {
                    Some(ground) => pbd_core::settlement::ground::reinstall(Some(ground)),
                    None => {
                        let cfg = *pbd_app::planet::terrain_config();
                        pbd_core::settlement::ground::install(Some(
                            pbd_core::settlement::ground::Ground::new(cfg, city.grounds.clone()),
                        ));
                    }
                }
                world.resource_mut::<LivePlanet>().city_pending = Some((k, city));
            }
            _ => pbd_core::settlement::ground::install(None),
        }
        pbd_core::roads::install_cleared(None);
        pbd_core::edits::Edits::default()
    };
    apply_look(world, target);
    // An ecumenopolis's run is an avenue kept clear of its towers, so the
    // saucer flies down a street of them (design 23y).
    let avenue = target.and_then(|k| {
        let l = world
            .resource::<IntroCutscene>()
            .voyage()?
            .landings
            .get(k)?
            .clone();
        pbd_core::planet_gen::TerrainConfig::for_generator(l.generator)?.ecumenopolis?;
        let f = *world.resource::<LivePlanet>().frames.get(k)?;
        let half = l.length_m * 0.5 + 400.0;
        let end = |x: f64| f.planet(l.kit_point(x, 0.0, 0.0)).normalize().as_vec3();
        Some((end(-half), end(half), AVENUE_HALF_M))
    });
    world.insert_resource(pbd_app::ecumenopolis::Avenue(avenue));
    // Built ahead in the black hold (design 27): put in place next frame.
    let kept = {
        let mut live = world.resource_mut::<LivePlanet>();
        live.kept
            .iter()
            .position(|(t, _)| *t == target)
            .map(|i| live.kept.remove(i).1)
    };
    let thread = match kept {
        Some(planet) => std::thread::Builder::new()
            .name("intro_planet".into())
            .spawn(move || planet)
            .expect("the intro planet's thread"),
        None => {
            let columns = world.resource::<pbd_app::config::ColumnSettings>().clone();
            let scatter = world.resource::<pbd_app::config::ScatterSettings>().clone();
            warn!(
                "INTRO_PLANET {} was not built ahead: building it now",
                name(world, target)
            );
            std::thread::Builder::new()
                .name("intro_planet".into())
                .spawn(move || PreparedPlanet::build_quietly(near, &columns, &scatter, &edits))
                .expect("the intro planet's thread")
        }
    };
    // the LOD begins no set of its own while this one builds
    world.resource_mut::<pbd_app::planet::LodRefresh>().paused = true;
    info!(
        "INTRO_PLANET building {} (generator {generator})",
        name(world, target)
    );
    world.resource_mut::<LivePlanet>().job = Some((target, thread, Instant::now()));
}

/// Tenebris's things set aside as the engine's planet leaves it: its
/// towns' ground and roads, its water's look, and its things in the world
/// hidden and held.
fn put_home_aside(world: &mut World) {
    let generator = pbd_app::planet::generator_version();
    let ground = pbd_core::settlement::ground::installed();
    let cleared = pbd_core::roads::installed_cleared();
    let water = world.resource::<pbd_app::config::WaterSettings>().clone();
    let scatter = world.resource::<pbd_app::config::ScatterSettings>().clone();
    // Tenebris's own things: every root of the world that is not the sky,
    // the cutscene's, a camera, a light or the UI.
    let mut roots = world.query_filtered::<(Entity, &Visibility), (
        Without<ChildOf>,
        Without<Camera>,
        Without<Node>,
        Without<Sprite>,
        Without<DirectionalLight>,
        Without<super::scene::SystemBody>,
        Without<super::scene::Stars>,
        Without<pbd_app::sky::SunDisc>,
        Without<MeshMaterial3d<pbd_app::sky::SkyMaterial>>,
        Without<super::intro::IntroSaucer>,
        Without<super::intro::IntroCabin>,
        Without<super::intro::IntroVortex>,
        Without<super::intro_worlds::WorldsUi>,
    )>();
    let hidden: Vec<(Entity, Visibility)> = roots
        .iter(world)
        .filter(|(_, v)| **v != Visibility::Hidden)
        .map(|(e, v)| (e, *v))
        .collect();
    for (entity, _) in &hidden {
        world.entity_mut(*entity).insert(Visibility::Hidden);
    }
    let mut bodies = world.query_filtered::<Entity, (
        With<avian3d::prelude::RigidBody>,
        Without<avian3d::prelude::RigidBodyDisabled>,
    )>();
    let frozen: Vec<Entity> = bodies.iter(world).collect();
    for entity in &frozen {
        world
            .entity_mut(*entity)
            .insert(avian3d::prelude::RigidBodyDisabled);
    }
    info!(
        "INTRO_PLANET Tenebris set aside: {} things hidden, {} held",
        hidden.len(),
        frozen.len()
    );
    world.resource_mut::<LivePlanet>().home = Some(Home {
        generator,
        ground,
        cleared,
        water,
        scatter,
        hidden,
        frozen,
    });
}

/// Tenebris's things back, as the engine's planet is Tenebris again.
fn restore_home(world: &mut World) {
    let Some(home) = world.resource_mut::<LivePlanet>().home.take() else {
        return;
    };
    for (entity, shown) in home.hidden {
        if let Ok(mut e) = world.get_entity_mut(entity) {
            e.insert(shown);
        }
    }
    for entity in home.frozen {
        if let Ok(mut e) = world.get_entity_mut(entity) {
            e.remove::<avian3d::prelude::RigidBodyDisabled>();
        }
    }
    world.insert_resource(home.water);
    world.insert_resource(home.scatter);
    info!("INTRO_PLANET Tenebris's things back");
}

/// The look of the world the planet is becoming: its sky, its water and
/// its biomes' sheets (`world_looks.ron`); Tenebris's own for `None`.
fn apply_look(world: &mut World, target: Option<usize>) {
    let generator = pbd_app::planet::generator_version();
    let look = world
        .resource::<LivePlanet>()
        .looks
        .iter()
        .find(|l| l.wears(generator))
        .cloned()
        .filter(|_| target.is_some());
    match look {
        None => {
            pbd_app::planet::set_biome_sheets(None);
            *world.resource_mut::<pbd_app::sky::SkyLook>() = default();
            if let Some(home) = world.resource::<LivePlanet>().home.as_ref() {
                let (water, scatter) = (home.water.clone(), home.scatter.clone());
                world.insert_resource(water);
                world.insert_resource(scatter);
            }
        }
        Some(look) => {
            pbd_app::planet::set_biome_sheets(Some(sheets(&look)));
            *world.resource_mut::<pbd_app::sky::SkyLook>() = look.sky();
            let mut water = world
                .resource::<LivePlanet>()
                .home
                .as_ref()
                .map(|h| h.water.clone())
                .unwrap_or_else(|| world.resource::<pbd_app::config::WaterSettings>().clone());
            look.water(&mut water);
            world.insert_resource(water);
            // nothing grows on a world without air: no grass, flowers or bushes
            let mut scatter = world
                .resource::<LivePlanet>()
                .home
                .as_ref()
                .map(|h| h.scatter.clone())
                .unwrap_or_else(|| world.resource::<pbd_app::config::ScatterSettings>().clone());
            if !look.air {
                scatter.grass_chance = 0.0;
                scatter.flower_chance = 0.0;
                scatter.bush_chance = 0.0;
            }
            world.insert_resource(scatter);
        }
    }
}

/// The air of the world `generator` names, published before anything
/// reads it (the weather's first maps at launch): its shell and its cloud.
/// Tenebris's for a generator with no look.
pub fn publish_air(generator: u32) {
    sky_look(generator).publish();
}

/// The air of the world `generator` names (`world_looks.ron`), Tenebris's
/// for a generator with no look: what its live dome and clouds are drawn
/// with, and so its far ones (design 40).
pub fn sky_look(generator: u32) -> pbd_app::sky::SkyLook {
    looks()
        .into_iter()
        .find(|l| l.wears(generator))
        .map(|l| l.sky())
        .unwrap_or_default()
}

/// A run launched on a visited world's generator (`--generator 1002`, the
/// previews of `intro-cutscene` design 23x) wears that world's look from the
/// start: its sheets, its sky and its water. Nothing for Tenebris.
pub fn launch_look(world: &mut World) {
    let generator = pbd_app::planet::generator_version();
    let Some(look) = looks().into_iter().find(|l| l.wears(generator)) else {
        return;
    };
    info!("INTRO_PLANET launched on generator {generator}: its look");
    pbd_app::planet::set_biome_sheets(Some(sheets(&look)));
    let sky = look.sky();
    // read by the weather's first maps, before the sky's system runs
    sky.publish();
    *world.resource_mut::<pbd_app::sky::SkyLook>() = sky;
    let mut water = world.resource::<pbd_app::config::WaterSettings>().clone();
    look.water(&mut water);
    world.insert_resource(water);
    if !look.air {
        let mut scatter = world.resource::<pbd_app::config::ScatterSettings>().clone();
        scatter.grass_chance = 0.0;
        scatter.flower_chance = 0.0;
        scatter.bush_chance = 0.0;
        world.insert_resource(scatter);
    }
}

/// The cutscene ended (or was skipped) away from Tenebris: its planet back
/// now, built on this thread, behind whatever screen ends it.
fn come_home_now(world: &mut World) {
    leave_city(world);
    world.resource_mut::<pbd_app::planet::LodRefresh>().paused = false;
    let job = world.resource_mut::<LivePlanet>().job.take();
    if let Some((target, thread, _)) = job
        && let Ok(planet) = thread.join()
        && target.is_none()
    {
        // Tenebris's own was being built: it is the one wanted
        pbd_app::planet::install_prepared(world, planet);
        world.resource_mut::<LivePlanet>().installed = None;
        apply_look(world, None);
        restore_home(world);
        return;
    }
    let away = world.resource::<LivePlanet>().installed.is_some()
        || world.resource::<LivePlanet>().home.is_some();
    if !away {
        return;
    }
    let generator = world
        .resource::<LivePlanet>()
        .home
        .as_ref()
        .map_or(pbd_core::terrain::GENERATOR_VERSION, |h| h.generator);
    if pbd_app::planet::generator_version() != generator {
        let began = Instant::now();
        let _ = pbd_app::planet::switch_generator(generator);
        if let Some(home) = world.resource::<LivePlanet>().home.as_ref() {
            pbd_core::settlement::ground::reinstall(home.ground.clone());
            pbd_core::roads::reinstall_cleared(home.cleared.clone());
        }
        apply_look(world, None);
        let near = world
            .query_filtered::<&Transform, With<pbd_app::walking::Walker>>()
            .iter(world)
            .next()
            .map_or(Vec3::Y, |t| {
                (t.translation.as_dvec3()
                    - world
                        .resource::<pbd_app::planet::PlanetRenderFrame>()
                        .center)
                    .as_vec3()
                    .normalize_or(Vec3::Y)
            });
        let edits = world
            .get_resource::<pbd_app::saves::WorldSave>()
            .map(|s| s.edits.clone())
            .unwrap_or_default();
        let planet = PreparedPlanet::build(
            near,
            world.resource::<pbd_app::config::ColumnSettings>(),
            world.resource::<pbd_app::config::ScatterSettings>(),
            &edits,
        );
        pbd_app::planet::install_prepared(world, planet);
        info!(
            "INTRO_PLANET Tenebris rebuilt at the end in {:.2} s",
            began.elapsed().as_secs_f32()
        );
    } else {
        apply_look(world, None);
    }
    restore_home(world);
    world.resource_mut::<LivePlanet>().installed = None;
}
