//! The simulated atmosphere in the app: `pbd_core::atmosphere` stepped with
//! the world clock and read by everything that shows weather.
//!
//! One state is PUBLISHED at a time (`Air::now`) and every reader uses it for
//! the whole frame, so the sky, the sea, the ground and the rain never disagree
//! about the weather. Stepping happens on a copy, on the async compute pool, so
//! a frame never waits on the weather; the copy is published whole when it is
//! done, never half-stepped. A capture steps in place instead, so its picture
//! is a function of its flags.
//!
//! With the state go the WEATHER MAPS: the atmosphere resampled onto two small
//! cube maps (cover, cloud top, precipitation and optical depth; the wind at
//! cloud height), which is how the GPU reads the weather per place. They are
//! built off the main thread with the state they describe.

use crate::config::AtmosphereConfig;
use crate::planet::terrain::terrain_config;
use crate::sky::Sun;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_core::atmosphere::{Atmosphere, AtmosphereSettings, Forcing};
use pbd_core::daylight::{Clock, DAY_S, START_HOUR, YEAR_DAYS};
use std::path::PathBuf;
use std::sync::Arc;

/// Texels along a weather map's cube face.
pub const MAP_SIZE: usize = 64;

/// How far behind the clock the weather may fall before it skips the gap
/// rather than stepping through it, seconds: a paused game, a load or a
/// `--day` jump should not make the next frames step an hour of weather.
const MAX_GAP_S: f64 = 60.0;

/// The most steps one task takes.
const MAX_STEPS: u32 = 30;

/// The weather maps, one `[f32; 4]` per texel, faces in the GPU's cube order
/// (+X, -X, +Y, -Y, +Z, -Z), rows down each face.
#[derive(Clone, Debug, Default)]
pub struct WeatherMaps {
    /// Cover 0..1, cloud top 0..1, precipitation in mm/h (negative for snow),
    /// the column's optical depth.
    pub cloud: Vec<[f32; 4]>,
    /// The wind at cloud height, m/s, body frame; w unused.
    pub wind: Vec<[f32; 4]>,
    /// What falls as a person sees it (`weather::shown_precipitation`): the
    /// rain seen 0..1, negative for snow, at the texel's own direction and
    /// unsmoothed, as the player's own rain is read. The world map draws its
    /// rain from this (`rain-matches-map`); it is not uploaded to the GPU.
    pub rain_seen: Vec<f32>,
}

/// The longest a blend between two shown states runs, seconds of world time
/// (`smooth-weather` decision 2): a held step that catches up thirty seconds
/// at once plays out over this, never in one frame.
pub const MAX_BLEND_S: f32 = 4.0;

/// A published state, as the shown pair holds it: the atmosphere, its maps,
/// and the world time it stands at.
#[derive(Clone)]
struct Published {
    atmosphere: Arc<Atmosphere>,
    maps: Arc<WeatherMaps>,
    at: f64,
}

/// What the weather SHOWS (`smooth-weather` decision 2): two published states
/// and how far it has come from the first to the second. Everything a player
/// sees of the weather - the cover and rain over them, the cloud and wind maps
/// the shaders read, the rain map, the rain shafts - mixes the pair by `t`,
/// so it moves continuously between the once-a-second states rather than
/// jumping at each. A state published during a blend waits for it to end; a
/// blend lasts the weather time between its states, one step to
/// [`MAX_BLEND_S`].
#[derive(Clone)]
pub struct Shown {
    from: Published,
    to: Published,
    /// How far from `from` to `to`, 0..1.
    pub t: f32,
    /// World seconds the blend takes.
    span_s: f32,
    /// The newest state, waiting for the blend to end.
    pending: Option<Published>,
    /// Bumped whenever the pair changes, so the GPU uploads it once.
    pub pair: u64,
    /// The world clock this last advanced at.
    clock: Option<f64>,
}

impl Shown {
    fn at(state: Published) -> Self {
        Shown {
            from: state.clone(),
            to: state,
            t: 1.0,
            span_s: 1.0,
            pending: None,
            pair: 1,
            clock: None,
        }
    }

    /// The state the blend runs from.
    pub fn from(&self) -> &Atmosphere {
        &self.from.atmosphere
    }

    /// The state the blend runs to.
    pub fn to(&self) -> &Atmosphere {
        &self.to.atmosphere
    }

    /// The pair's maps, from and to.
    pub fn maps(&self) -> (&Arc<WeatherMaps>, &Arc<WeatherMaps>) {
        (&self.from.maps, &self.to.maps)
    }

    /// Show `state` at once: a capture, a first state, a clock that jumped.
    fn snap(&mut self, state: Published) {
        self.from = state.clone();
        self.to = state;
        self.t = 1.0;
        self.pending = None;
        self.pair += 1;
    }

    /// Show the newest state there is at once.
    fn snap_to_newest(&mut self) {
        let newest = self.pending.take().unwrap_or_else(|| self.to.clone());
        self.snap(newest);
    }

    /// Advance by the world clock, now at `clock` seconds; `dt_s` is the
    /// weather's step. A clock that went back or leapt more than
    /// [`MAX_GAP_S`] snaps to the newest state: a load, the time slider or a
    /// `--day` jump moves the sun at once, and the weather goes with it.
    pub fn advance(&mut self, clock: f64, dt_s: f32) {
        let step = self.clock.map_or(0.0, |last| clock - last);
        self.clock = Some(clock);
        if !(0.0..=MAX_GAP_S).contains(&step) {
            self.snap_to_newest();
            return;
        }
        self.t += step as f32 / self.span_s;
        if self.t < 1.0 {
            return;
        }
        match self.pending.take() {
            Some(next) => {
                let past = (self.t - 1.0) * self.span_s;
                self.from = std::mem::replace(&mut self.to, next);
                self.span_s = ((self.to.at - self.from.at) as f32).clamp(dt_s, MAX_BLEND_S);
                self.t = (past / self.span_s).min(1.0);
                self.pair += 1;
            }
            None => self.t = 1.0,
        }
    }

    /// A value read off each state of the pair, mixed by how far the blend
    /// has come.
    pub fn mix(&self, read: impl Fn(&Atmosphere) -> f32) -> f32 {
        let a = read(self.from());
        a + (read(self.to()) - a) * self.t
    }
}

/// The atmosphere as the app holds it.
#[derive(Resource)]
pub struct Air {
    /// The latest complete state: what is stepped, saved, struck by lightning
    /// and read by the map and the overlays. What a player SEES of the weather
    /// reads [`Air::shown`], which runs smoothly toward this.
    pub now: Arc<Atmosphere>,
    /// The maps of that state.
    pub maps: Arc<WeatherMaps>,
    /// What is shown: the pair of states the view is running between.
    pub shown: Shown,
    /// Bumped whenever `now` changes, so a consumer can tell a new state.
    pub generation: u64,
    /// World time the state stands at, seconds.
    pub at_seconds: f64,
    /// Step in place rather than on the pool: captures.
    pub in_place: bool,
    task: Option<Task<Stepped>>,
}

struct Stepped {
    atmosphere: Atmosphere,
    maps: WeatherMaps,
    at_seconds: f64,
}

/// The shipped settled climates, `assets/climate`, resolved as the config
/// directory is.
fn climate_dir() -> PathBuf {
    crate::paths::assets_dir().join("climate")
}

/// Where in the year a shipped settled state stands, seconds: `START_HOUR` of
/// day 0, where `Clock::default` opens (`examples/settle_climate.rs` stops at a
/// whole number of years plus that).
pub fn settled_at_s() -> f64 {
    f64::from(START_HOUR) / 24.0 * f64::from(DAY_S)
}

/// The settled climate shipped for these settings and this world's terrain
/// generator, as `Atmosphere::to_bytes` wrote it:
/// `assets/climate/settled-g<generator>-l<level>.bin`, made by
/// `examples/settle_climate.rs` with the settings in the `.ron` beside it
/// (`climate-balance` decision 8). The generator is in the name because the
/// climate reads the biomes (`bigger-biomes` decision 6). `None`, with a
/// warning, when none is shipped for this generator and level or it was made
/// with other settings: a state settled under other physics or on other
/// ground is not this world's climate, and the world spins up from rest
/// instead, starting below its mean (finding 9) until it is remade.
pub fn shipped_settled(settings: &AtmosphereSettings) -> Option<Vec<u8>> {
    shipped_settled_for(crate::planet::generator_version(), settings)
}

/// [`shipped_settled`] for a given generator.
pub fn shipped_settled_for(generator: u32, settings: &AtmosphereSettings) -> Option<Vec<u8>> {
    let name = climate_dir().join(format!("settled-g{generator}-l{}", settings.level));
    let ron = name.with_extension("ron");
    let made_with: AtmosphereSettings = match std::fs::read_to_string(&ron) {
        Ok(text) => match ron::from_str(&text) {
            Ok(made_with) => made_with,
            Err(error) => {
                warn!("{}: {error}", ron.display());
                return None;
            }
        },
        Err(_) => {
            warn!(
                "no settled climate is shipped for generator {generator} at level {} ({}); spinning up from rest",
                settings.level,
                ron.display()
            );
            return None;
        }
    };
    if made_with != *settings {
        warn!(
            "{} was made with other atmosphere settings; spinning up from rest. Remake it with \
             `cargo run --release -p pbd-core --example settle_climate -- {}` (it settles on the \
             current generator, {})",
            ron.display(),
            settings.level,
            pbd_core::terrain::GENERATOR_VERSION
        );
        return None;
    }
    std::fs::read(name.with_extension("bin")).ok()
}

impl Air {
    /// A world's atmosphere: its saved state if it has one that fits; for a
    /// world with none, the settled climate shipped for these settings
    /// (`climate-balance` decision 8), brought to `seconds`; and only when
    /// neither fits, a new one spun up from rest to `seconds`. Any stepping
    /// runs here, before the first frame.
    pub fn open(
        settings: AtmosphereSettings,
        seed: u64,
        saved: Option<&[u8]>,
        seconds: f64,
    ) -> Self {
        let mut atmosphere = Atmosphere::new(terrain_config(), settings, seed);
        let restored = saved.is_some_and(|bytes| match atmosphere.restore(bytes) {
            Ok(()) => true,
            Err(error) => {
                warn!("the saved weather could not be used ({error}); starting fresh");
                false
            }
        });
        let settled = !restored
            && shipped_settled(&settings).is_some_and(|bytes| match atmosphere.restore(&bytes) {
                Ok(()) => true,
                Err(error) => {
                    warn!("the shipped settled climate could not be used ({error})");
                    false
                }
            });
        if settled {
            // The settled state stands at `START_HOUR` on a year's first day,
            // where a new world's clock opens. A clock a little past that is
            // stepped to exactly; one elsewhere in the year gets the usual
            // spin-up, from the settled state rather than from rest, so its
            // air and ground come round to the hour and its sea keeps its heat.
            let year_s = YEAR_DAYS * f64::from(DAY_S);
            let gap = (seconds - settled_at_s()).rem_euclid(year_s);
            let span = if gap <= f64::from(settings.spinup_s) {
                gap
            } else {
                f64::from(settings.spinup_s)
            };
            let steps = (span / f64::from(settings.dt_s)).round() as u64;
            for i in 0..steps {
                let t = seconds - (steps - i) as f64 * f64::from(settings.dt_s);
                atmosphere.step(Clock { seconds: t }.sun(), &[]);
            }
            info!(
                "weather: the settled climate for level {}, {:.2} C over the whole surface, \
                 {steps} steps to the clock",
                settings.level,
                atmosphere.mean_surface_c()
            );
        } else if !restored {
            let started = std::time::Instant::now();
            atmosphere.spin_up(|t| Clock { seconds: t }.sun(), seconds);
            info!(
                "weather spun up: {} cells, {:.0} s of weather in {:.1} s",
                atmosphere.grid.len(),
                settings.spinup_s,
                started.elapsed().as_secs_f32()
            );
        }
        let now = Arc::new(atmosphere);
        let maps = Arc::new(weather_maps(&now));
        Air {
            shown: Shown::at(Published {
                atmosphere: now.clone(),
                maps: maps.clone(),
                at: seconds,
            }),
            now,
            maps,
            generation: 1,
            at_seconds: seconds,
            in_place: false,
            task: None,
        }
    }

    /// Take `steps` steps at once, here, with this forcing: the capture
    /// harness's `--weather-at` and a forced storm's warm-up.
    pub fn run(&mut self, steps: u32, forcing: &[Forcing]) {
        let stepped = step_copy(&self.now, self.at_seconds, steps, forcing.to_vec());
        self.publish(stepped, true);
    }

    /// Whether a step is running on the pool.
    pub fn stepping(&self) -> bool {
        self.task.is_some()
    }

    /// Make `stepped` the newest state. `snap` shows it at once, as a
    /// capture and the harness's runs do; otherwise it waits its turn in the
    /// shown pair.
    fn publish(&mut self, stepped: Stepped, snap: bool) {
        // A trim held at its limit means the heat terms are badly off again
        // (`climate-balance` decision 4), so it is said once when it starts
        // and once when it ends.
        let (was, now) = (
            self.now.sun_trim_at_limit(),
            stepped.atmosphere.sun_trim_at_limit(),
        );
        if now && !was {
            warn!(
                "the sun's trim is held at its limit, {:.2}: the planet's mean is {:.1} C against a target of {:?}",
                stepped.atmosphere.sun_trim,
                stepped.atmosphere.mean_surface_c(),
                stepped.atmosphere.settings.target_mean_c
            );
        } else if was && !now {
            info!(
                "the sun's trim is back inside its limits, at {:.2}",
                stepped.atmosphere.sun_trim
            );
        }
        self.now = Arc::new(stepped.atmosphere);
        self.maps = Arc::new(stepped.maps);
        self.at_seconds = stepped.at_seconds;
        self.generation += 1;
        let published = Published {
            atmosphere: self.now.clone(),
            maps: self.maps.clone(),
            at: self.at_seconds,
        };
        if snap || self.in_place {
            self.shown.snap(published);
        } else {
            self.shown.pending = Some(published);
        }
    }
}

/// Step a copy of `from` for `steps` fixed steps starting at world time
/// `start`, with the sun off the clock, and make its maps.
fn step_copy(from: &Atmosphere, start: f64, steps: u32, forcing: Vec<Forcing>) -> Stepped {
    let mut atmosphere = from.clone();
    let dt = atmosphere.settings.dt_s as f64;
    for i in 0..steps {
        let t = start + (i as f64 + 1.0) * dt;
        atmosphere.step(Clock { seconds: t }.sun(), &forcing);
    }
    let maps = weather_maps(&atmosphere);
    Stepped {
        atmosphere,
        maps,
        at_seconds: start + steps as f64 * dt,
    }
}

/// The direction a cube-map texel looks along, in the GPU's convention (the
/// one WGSL's `textureSample` on a `texture_cube` uses).
pub fn cube_direction(face: usize, row: usize, column: usize, size: usize) -> Vec3 {
    let s = (column as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let t = (row as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let d = match face {
        0 => Vec3::new(1.0, -t, -s),
        1 => Vec3::new(-1.0, -t, s),
        2 => Vec3::new(s, 1.0, t),
        3 => Vec3::new(s, -1.0, -t),
        4 => Vec3::new(s, -t, 1.0),
        _ => Vec3::new(-s, -t, -1.0),
    };
    d.normalize()
}

/// Resample the atmosphere onto the two weather maps.
pub fn weather_maps(atmosphere: &Atmosphere) -> WeatherMaps {
    let texels = 6 * MAP_SIZE * MAP_SIZE;
    let settings = atmosphere.settings;
    // A thin-aired world's fewer clouds (`intro-cutscene` 23y): 1 on Tenebris.
    let thin = crate::sky::cloud_cover();
    let mut maps = WeatherMaps {
        cloud: Vec::with_capacity(texels),
        wind: Vec::with_capacity(texels),
        rain_seen: Vec::with_capacity(texels),
    };
    for face in 0..6 {
        for row in 0..MAP_SIZE {
            for column in 0..MAP_SIZE {
                let direction = cube_direction(face, row, column, MAP_SIZE);
                maps.rain_seen.push(pbd_core::weather::shown_precipitation(
                    &atmosphere.sample(direction),
                ));
                let s = smoothed(atmosphere, direction);
                let rain_mmh = s.rain_rate * 3600.0 * if s.snow { -1.0 } else { 1.0 };
                maps.cloud.push([
                    s.cover * thin,
                    s.cloud_top,
                    rain_mmh * thin * thin,
                    s.optical_depth * thin,
                ]);
                // The wind that CARRIES the cloud, which is what its detail has
                // to drift with: the steering blend at the cloud's pace. The
                // full upper wind, which this was, slid the texture across its
                // own cloud faster than the cloud moved (`calm-clouds`).
                let carried = s.wind.lerp(s.upper, settings.cloud_steering) * settings.cloud_pace;
                maps.wind.push([carried.x, carried.y, carried.z, 0.0]);
            }
        }
    }
    maps
}

/// The atmosphere at a texel, averaged over a small disc round it: the cells
/// are 181 m apart and a texel 118 m, so a single sample would hand the GPU
/// the cells' own facets, and a cloud's edge would trace them.
fn smoothed(atmosphere: &Atmosphere, direction: Vec3) -> pbd_core::atmosphere::Sample {
    let reach = 90.0 / atmosphere.grid.radius;
    let u = direction.any_orthonormal_vector();
    let v = direction.cross(u);
    let mut sum = atmosphere.sample(direction);
    let mut weight = 1.0;
    for k in 0..6 {
        let angle = k as f32 * std::f32::consts::TAU / 6.0;
        let (sin, cos) = angle.sin_cos();
        let s = atmosphere.sample((direction + (u * cos + v * sin) * reach).normalize());
        sum.cover += s.cover;
        sum.cloud_top += s.cloud_top;
        sum.rain_rate += s.rain_rate;
        sum.optical_depth += s.optical_depth;
        sum.upper += s.upper;
        weight += 1.0;
    }
    sum.cover /= weight;
    sum.cloud_top /= weight;
    sum.rain_rate /= weight;
    sum.optical_depth /= weight;
    sum.upper /= weight;
    sum
}

/// The cloud the clouds read at a direction, before a world's own
/// `cloud_cover`: the weather overlay's Cloud reading (`Overlay::Cloud`, the
/// simulation's cover) smoothed as the cloud map smooths it, the cloud's
/// top, 0..1, and the column's optical depth: the cloud map's lanes
/// (`intro-cutscene` design 40: a far world's painted clouds).
pub fn cloud_seen(atmosphere: &Atmosphere, direction: Vec3) -> pbd_core::cloud_puffs::Look {
    let s = smoothed(atmosphere, direction);
    pbd_core::cloud_puffs::Look {
        cover: pbd_core::overlay::Overlay::Cloud.texel(&s)[0] / 100.0,
        top: s.cloud_top,
        optical_depth: s.optical_depth,
    }
}

/// Where the weather slider is brewing a storm: at the player, at the
/// slider's strength.
fn forcing_here(weather: &crate::weather::Weather, strength: f32) -> Vec<Forcing> {
    if strength > 0.0 && weather.here != Vec3::ZERO {
        vec![Forcing {
            direction: weather.here,
            strength,
        }]
    } else {
        Vec::new()
    }
}

/// Collect a finished step and start the next one when the clock has moved a
/// step past the published state.
pub fn advance_air(
    mut air: ResMut<Air>,
    sun: Res<Sun>,
    forcing: Res<crate::weather::StormForcing>,
    weather: Res<crate::weather::Weather>,
    lod: Option<Res<crate::planet::LodRefresh>>,
) {
    if let Some(task) = air.task.as_mut() {
        match block_on(future::poll_once(task)) {
            Some(stepped) => {
                air.task = None;
                air.publish(stepped, false);
            }
            None => return,
        }
    }
    let dt = air.now.settings.dt_s as f64;
    let now = sun.clock.seconds;
    if now < air.at_seconds || now - air.at_seconds > MAX_GAP_S {
        // The clock went back (a world loaded) or leapt ahead: the weather
        // picks up from here rather than replaying or skipping in steps.
        air.at_seconds = now;
        return;
    }
    let behind = ((now - air.at_seconds) / dt).floor() as u32;
    if behind == 0 {
        return;
    }
    // Never step while the fine set is being rebuilt: each is harmless alone,
    // but the two at once left the frame no core, and a hitch landed every
    // second of a low flight (`far-side-flight`: 11 frames over 16.7 ms on the
    // route, 2 with the air frozen). The step waits and catches up in one go.
    if !air.in_place && lod.is_some_and(|lod| lod.in_flight_s().is_some()) {
        return;
    }
    let steps = behind.min(MAX_STEPS);
    let forcing = forcing_here(&weather, forcing.0);
    if air.in_place {
        air.run(steps, &forcing);
        return;
    }
    let from = air.now.clone();
    let start = air.at_seconds;
    air.task = Some(
        AsyncComputeTaskPool::get().spawn(async move { step_copy(&from, start, steps, forcing) }),
    );
}

/// Run what is shown toward the newest state by the world clock
/// (`smooth-weather` decision 2). A capture shows each state as it is made.
pub fn blend_air(mut air: ResMut<Air>, sun: Res<Sun>) {
    if air.in_place {
        return;
    }
    let dt = air.now.settings.dt_s;
    air.shown.advance(sun.clock.seconds, dt);
}

/// A capture with the storm forcing on brews its storm before the picture:
/// the atmosphere is stepped here with the forcing at the spawn until the
/// storm has had time to form. Runs once, on the first frame that knows where
/// the player is.
pub fn warm_capture(
    mut air: ResMut<Air>,
    forcing: Res<crate::weather::StormForcing>,
    weather: Res<crate::weather::Weather>,
    config: Res<AtmosphereConfig>,
    mut done: Local<bool>,
) {
    if *done || !air.in_place || weather.here == Vec3::ZERO {
        return;
    }
    *done = true;
    if forcing.0 > 0.0 {
        let steps = (config.0.forcing_s * 8.0 / config.0.dt_s).ceil() as u32;
        let brew = forcing_here(&weather, forcing.0);
        air.run(steps, &brew);
    }
}

#[cfg(test)]
mod settled_tests {
    use super::*;

    /// Every shipped settled state was made with the settings the game runs:
    /// the code defaults, which `atmosphere.ron` is held equal to, at its
    /// level (`climate-balance` task 3.2b). A knob turned without remaking
    /// the states fails here rather than quietly starting worlds cold.
    ///
    /// Each is named for the generator it settled on (`bigger-biomes`
    /// decision 6), and the current generator's ship at levels 3 and 5.
    #[test]
    fn the_shipped_settled_climates_are_made_with_the_running_settings() {
        let mut shipped = Vec::new();
        for entry in std::fs::read_dir(climate_dir()).expect("assets/climate") {
            let name = entry.expect("an entry").file_name();
            let name = name.to_string_lossy();
            // A state is its settings (`.ron`) and its bytes (`.bin`); the
            // settings are what is checked, and the bytes must be beside them.
            let Some((stem, extension)) = name.rsplit_once('.') else {
                continue;
            };
            let Some((generator, level)) = stem
                .strip_prefix("settled-g")
                .and_then(|rest| rest.split_once("-l"))
            else {
                assert!(
                    !name.starts_with("settled-"),
                    "{name} does not name its generator and level"
                );
                continue;
            };
            let generator: u32 = generator.parse().expect("a generator");
            let level: u32 = level.parse().expect("a level");
            if extension != "ron" {
                continue;
            }
            let settings = AtmosphereSettings {
                level,
                ..Default::default()
            };
            assert!(
                shipped_settled_for(generator, &settings).is_some(),
                "{name} was not made with the running settings, or has no state beside it"
            );
            shipped.push((generator, level));
        }
        let current = pbd_core::terrain::GENERATOR_VERSION;
        assert!(
            shipped.contains(&(current, 3)),
            "level 3 ships, for the fish test"
        );
        assert!(
            shipped.contains(&(current, 5)),
            "level 5 ships, the game's own level"
        );
    }

    /// Each generator's worlds open on the climate settled on its own ground:
    /// the climate reads the biomes, so a version-4 world never opens on a
    /// state settled on version 5's, and a generator with none shipped spins
    /// up from rest (`bigger-biomes` decision 6, task 3.1a).
    #[test]
    fn a_world_opens_on_its_own_generators_settled_climate() {
        let settings = AtmosphereSettings {
            level: 3,
            ..Default::default()
        };
        let old = shipped_settled_for(4, &settings).expect("version 4 ships level 3");
        let new = shipped_settled_for(5, &settings).expect("version 5 ships level 3");
        assert_ne!(old, new, "two grounds, two settled climates");
        assert_eq!(shipped_settled_for(99, &settings), None);
    }

    /// A new world opens on the settled state, exactly, when its clock opens
    /// where the state stands; a little later, it is stepped there and still
    /// holds 15 +/- 0.5 C; and with other settings it spins up from rest.
    #[test]
    fn a_new_world_opens_on_the_settled_climate() {
        let settings = AtmosphereSettings {
            level: 3,
            ..Default::default()
        };
        let shipped = shipped_settled(&settings).expect("level 3 is shipped");
        let opening = Clock::default().seconds;
        assert!((opening.rem_euclid(YEAR_DAYS * f64::from(DAY_S)) - settled_at_s()).abs() < 1e-6);
        let air = Air::open(settings, terrain_config().seed, None, opening);
        // Opened on the shipped state as it is: every field the shipped
        // file holds comes back byte for byte (after its eight-byte header,
        // which a state saved now writes as the newer layout), and the
        // ground's wetness, which it does not hold (`wildfire` 2.1), starts
        // at the biome's.
        let opened = air.now.to_bytes();
        assert_eq!(
            &opened[8..shipped.len()],
            &shipped[8..],
            "opened on the shipped state as it is"
        );
        assert_eq!(air.now.ground_wet, air.now.surface.wetness);
        let mean = air.now.mean_surface_c();
        assert!(
            (mean - 15.0).abs() < 0.5,
            "a new world opens at {mean:.2} C"
        );
        let noon = Clock::at_hour(12.0).seconds;
        let later = Air::open(settings, terrain_config().seed, None, noon);
        let mean = later.now.mean_surface_c();
        assert!(
            (mean - 15.0).abs() < 0.5,
            "at noon a new world is at {mean:.2} C"
        );
        assert_ne!(later.now.to_bytes(), shipped, "stepped on to noon");
        let other = AtmosphereSettings {
            target_mean_c: Some(20.0),
            ..settings
        };
        assert!(
            shipped_settled(&other).is_none(),
            "other settings are not settled"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every texel of a face looks out through that face, and neighbouring
    /// texels look nearly the same way: the convention is the cube's, not a
    /// scramble of it.
    #[test]
    fn cube_texels_look_out_through_their_own_face() {
        let axes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
        for (face, axis) in axes.iter().enumerate() {
            for (row, column) in [(0, 0), (0, 63), (63, 0), (31, 32), (63, 63)] {
                let d = cube_direction(face, row, column, 64);
                assert!(
                    d.dot(*axis) >= 0.57,
                    "face {face} texel {row},{column}: {d:?}"
                );
            }
            let a = cube_direction(face, 10, 10, 64);
            let b = cube_direction(face, 10, 11, 64);
            assert!(a.angle_between(b) < 0.05);
        }
        // The face orientation the GPU uses: +X's first column looks toward +Z
        // and its first row toward +Y.
        assert!(cube_direction(0, 32, 0, 64).z > 0.5);
        assert!(cube_direction(0, 0, 32, 64).y > 0.5);
        assert!(cube_direction(4, 32, 0, 64).x < -0.5);
    }

    /// A far world's painted cloud (`intro-cutscene` 40) is the cover the
    /// live clouds read: the cloud map's cover channel, before the world's
    /// own multiplier, at every texel, and the same cloud tops.
    #[test]
    fn the_far_clouds_read_the_cover_the_clouds_read() {
        let settings = AtmosphereSettings {
            level: 3,
            ..Default::default()
        };
        let air = Air::open(
            settings,
            terrain_config().seed,
            None,
            Clock::default().seconds,
        );
        let thin = crate::sky::cloud_cover();
        let maps = weather_maps(&air.now);
        if crate::sky::cloud_cover() != thin || thin <= 0.0 {
            return; // another test published a look meanwhile
        }
        let mut cloudy = 0;
        for i in (0..maps.cloud.len()).step_by(97) {
            let (face, rest) = (i / (MAP_SIZE * MAP_SIZE), i % (MAP_SIZE * MAP_SIZE));
            let d = cube_direction(face, rest / MAP_SIZE, rest % MAP_SIZE, MAP_SIZE);
            let seen = cloud_seen(&air.now, d);
            assert!(
                (seen.cover * thin - maps.cloud[i][0]).abs() < 1e-4,
                "texel {i}"
            );
            assert!((seen.top - maps.cloud[i][1]).abs() < 1e-4, "texel {i}");
            let od = seen.optical_depth * thin;
            assert!(
                (od - maps.cloud[i][3]).abs() < 1e-3 * od.max(1.0),
                "texel {i}"
            );
            cloudy += usize::from(seen.cover > 0.05);
        }
        assert!(cloudy > 0, "the settled climate has cloud");
    }

    /// States for the shown pair's tests: one small atmosphere, copied with
    /// its step count set to `n`, which is what `mix` reads back.
    fn numbered(n: u64, at: f64) -> Published {
        thread_local! {
            static BASE: Atmosphere = Atmosphere::new(
                terrain_config(),
                AtmosphereSettings { level: 2, ..Default::default() },
                1,
            );
        }
        let mut atmosphere = BASE.with(|a| a.clone());
        atmosphere.step = n;
        Published {
            atmosphere: Arc::new(atmosphere),
            maps: Arc::new(WeatherMaps::default()),
            at,
        }
    }

    /// Advance at 60 frames a second for `seconds` from `clock`, returning
    /// the shown step count each frame.
    fn play(shown: &mut Shown, clock: &mut f64, seconds: f64) -> Vec<f32> {
        let frames = (seconds * 60.0).round() as u32;
        (0..frames)
            .map(|_| {
                *clock += 1.0 / 60.0;
                shown.advance(*clock, 1.0);
                shown.mix(|a| a.step as f32)
            })
            .collect()
    }

    fn largest_move(seen: &[f32]) -> f32 {
        seen.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    /// An ordinary step plays over its second with no jump between frames,
    /// and arrives (`smooth-weather` decision 2).
    #[test]
    fn a_step_plays_over_its_second() {
        let mut shown = Shown::at(numbered(0, 0.0));
        let mut clock = 0.0;
        shown.advance(clock, 1.0);
        shown.pending = Some(numbered(1, 1.0));
        let seen = play(&mut shown, &mut clock, 1.5);
        assert!(
            largest_move(&seen) <= 1.0 / 60.0 + 1e-4,
            "{}",
            largest_move(&seen)
        );
        assert!(
            (seen[29] - 0.5).abs() < 0.02,
            "half way at half a second: {}",
            seen[29]
        );
        assert_eq!(*seen.last().unwrap(), 1.0, "and it arrives");
    }

    /// Thirty steps published at once play out over the cap, never in a
    /// frame; a state published meanwhile waits its turn.
    #[test]
    fn a_held_step_plays_over_the_cap_and_a_new_one_waits() {
        let mut shown = Shown::at(numbered(0, 0.0));
        let mut clock = 0.0;
        shown.advance(clock, 1.0);
        shown.pending = Some(numbered(30, 30.0));
        let first = play(&mut shown, &mut clock, 1.0);
        shown.pending = Some(numbered(31, 31.0));
        let rest = play(&mut shown, &mut clock, 4.5);
        let seen: Vec<f32> = first.into_iter().chain(rest).collect();
        let fastest = 30.0 / (MAX_BLEND_S * 60.0);
        assert!(
            largest_move(&seen) <= fastest + 1e-3,
            "{}",
            largest_move(&seen)
        );
        let at_cap = seen[(MAX_BLEND_S * 60.0) as usize - 1];
        assert!(
            (at_cap - 30.0).abs() < 0.3,
            "the thirty steps take the cap: {at_cap}"
        );
        assert!(*seen.last().unwrap() > 30.0, "then the waiting one plays");
        assert!(seen.windows(2).all(|w| w[1] >= w[0]), "never backwards");
    }

    /// A clock that jumps - a load, the time slider - shows the newest state
    /// at once, and so does a clock that goes back.
    #[test]
    fn a_clock_that_jumps_snaps_to_the_newest_state() {
        let mut shown = Shown::at(numbered(0, 0.0));
        shown.advance(0.0, 1.0);
        shown.pending = Some(numbered(1, 1.0));
        shown.advance(0.2, 1.0);
        assert!(shown.t < 1.0);
        shown.pending = Some(numbered(2, 2.0));
        shown.advance(500.0, 1.0);
        assert_eq!((shown.from().step, shown.to().step, shown.t), (2, 2, 1.0));
        shown.pending = Some(numbered(3, 3.0));
        shown.advance(10.0, 1.0);
        assert_eq!(
            shown.mix(|a| a.step as f32),
            3.0,
            "a clock gone back snaps too"
        );
    }

    /// A measurement instrument for the `smooth-weather` change's chart: the
    /// place among 3,000 whose rain switched most often in three minutes, a
    /// second at a time, as `t_s,cover,rain_switched,rain_seen` - the rain as it
    /// was shown before the change (the cover where it rains, nothing where it
    /// does not) and the rain seen after it. Written to the path in
    /// `PBD_RAIN_CSV`. Run with
    /// `PBD_RAIN_CSV=out.csv cargo test -p pbd-app --lib rain_at_one_place -- --ignored`.
    #[test]
    #[ignore]
    fn rain_at_one_place() {
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let start = 0.4 * pbd_core::daylight::DAY_S as f64;
        let air = Air::open(settings, terrain_config().seed, None, start);
        let mut atmosphere = (*air.now).clone();
        let places = 3000;
        let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        let points: Vec<Vec3> = (0..places)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / places as f32;
                let r = (1.0 - y * y).sqrt();
                let a = golden * i as f32;
                Vec3::new(r * a.cos(), y, r * a.sin())
            })
            .collect();
        let threshold = settings.raining_rate;
        let seconds = 180;
        let mut rows: Vec<Vec<(f32, f32, f32)>> = vec![Vec::new(); places];
        let mut t = start;
        for _ in 0..=seconds {
            for (k, p) in points.iter().enumerate() {
                let s = atmosphere.sample(*p);
                let switched = if s.rain_rate >= threshold {
                    s.cover
                } else {
                    0.0
                };
                rows[k].push((s.cover, switched, s.rain_seen));
            }
            t += settings.dt_s as f64;
            atmosphere.step(Clock { seconds: t }.sun(), &[]);
        }
        let flips = |row: &Vec<(f32, f32, f32)>| {
            row.windows(2)
                .filter(|w| (w[0].1 > 0.0) != (w[1].1 > 0.0))
                .count()
        };
        let (best, row) = rows
            .iter()
            .enumerate()
            .max_by_key(|(_, row)| flips(row))
            .expect("places");
        let mut csv = format!(
            "# place {best} of {places}: {:?}; the rain switched {} times in {seconds} s\n\
             t_s,cover,rain_switched,rain_seen\n",
            points[best],
            flips(row)
        );
        for (i, (cover, switched, seen)) in row.iter().enumerate() {
            csv += &format!("{i},{cover:.4},{switched:.4},{seen:.4}\n");
        }
        let path = std::env::var("PBD_RAIN_CSV").unwrap_or_else(|_| "rain-at-one-place.csv".into());
        std::fs::write(&path, csv).expect("the chart's data");
        eprintln!("wrote {path}: place {best}, {} switches", flips(row));
    }

    /// A measurement instrument for the `calm-clouds` change: how fast the
    /// cloud the player sees moves and changes, off the shipped atmosphere.
    /// The wind at cloud height (what drifts the detail), what that is as an
    /// angle a second overhead at the cloud base, and how much of the cover
    /// map changes between one published map and the next. Run with
    /// `cargo test -p pbd-app --release --lib cloud_pace -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn cloud_pace() {
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let start = 0.4 * pbd_core::daylight::DAY_S as f64;
        let air = Air::open(settings, terrain_config().seed, None, start);
        let mut atmosphere = (*air.now).clone();
        let mut before = weather_maps(&atmosphere);
        let speeds: Vec<f32> = before
            .wind
            .iter()
            .map(|w| Vec3::new(w[0], w[1], w[2]).length())
            .collect();
        let mut sorted = speeds.clone();
        sorted.sort_by(f32::total_cmp);
        let mean = speeds.iter().sum::<f32>() / speeds.len() as f32;
        let p90 = sorted[sorted.len() * 9 / 10];
        let base_m = crate::sky::cloud_radius() - crate::planet::terrain::planet_radius();
        eprintln!(
            "wind the cloud detail drifts with: mean {mean:.1} m/s, 90th percentile {p90:.1} m/s; \
             overhead at the {base_m:.0} m base that is {:.2} deg/s mean, {:.2} deg/s p90",
            (mean / base_m).to_degrees(),
            (p90 / base_m).to_degrees()
        );
        let steering: Vec<f32> = atmosphere
            .wind
            .iter()
            .zip(&atmosphere.upper)
            .map(|(w, u)| (w.lerp(*u, settings.cloud_steering) * settings.cloud_pace).length())
            .collect();
        let surface: f32 =
            atmosphere.wind.iter().map(|w| w.length()).sum::<f32>() / atmosphere.wind.len() as f32;
        let steer = steering.iter().sum::<f32>() / steering.len() as f32;
        eprintln!(
            "per cell: surface wind {surface:.1} m/s, the steering wind that carries the \
             cloud {steer:.1} m/s ({:.2} deg/s overhead)",
            (steer / base_m).to_degrees()
        );
        let mut t = start;
        for steps in [1u32, 1, 1, 5, 30] {
            for _ in 0..steps {
                t += settings.dt_s as f64;
                atmosphere.step(Clock { seconds: t }.sun(), &[]);
            }
            let after = weather_maps(&atmosphere);
            let deltas: Vec<f32> = before
                .cloud
                .iter()
                .zip(&after.cloud)
                .map(|(a, b)| (a[0] - b[0]).abs())
                .collect();
            let mean = deltas.iter().sum::<f32>() / deltas.len() as f32;
            let moved = deltas.iter().filter(|d| **d > 0.05).count();
            eprintln!(
                "cover after {steps} step(s) of {} s: mean change {mean:.4}, {:.1}% of texels \
                 change by more than 0.05",
                settings.dt_s,
                100.0 * moved as f32 / deltas.len() as f32
            );
            before = after;
        }
    }

    /// A measurement instrument for the `smooth-weather` change: how far the
    /// weather the player sees moves at each published state, and how hard
    /// rain switches on. Per publish (one step, and the three and thirty a
    /// held step catches up with), the cover map's largest and 99th-percentile
    /// change; then, over ten minutes at 3,000 places, every time a place
    /// starts or stops raining, the rain intensity it jumps by (the cover
    /// there, `weather::rain_at`), and how many seconds the rain rate takes to
    /// climb from half the threshold to it and on to twice it. Run with
    /// `cargo test -p pbd-app --lib weather_steps -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn weather_steps() {
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let start = 0.4 * pbd_core::daylight::DAY_S as f64;
        let air = Air::open(settings, terrain_config().seed, None, start);
        let mut atmosphere = (*air.now).clone();
        let mut t = start;
        let mut before = weather_maps(&atmosphere);
        for steps in [1u32, 1, 1, 3, 30] {
            for _ in 0..steps {
                t += settings.dt_s as f64;
                atmosphere.step(Clock { seconds: t }.sun(), &[]);
            }
            let after = weather_maps(&atmosphere);
            let mut deltas: Vec<f32> = before
                .cloud
                .iter()
                .zip(&after.cloud)
                .map(|(a, b)| (a[0] - b[0]).abs())
                .collect();
            deltas.sort_by(f32::total_cmp);
            let share = |over: f32| {
                100.0 * deltas.iter().filter(|d| **d > over).count() as f32 / deltas.len() as f32
            };
            eprintln!(
                "one publish of {steps} step(s): cover moves by at most {:.3}, 99th percentile \
                 {:.4}; {:.2}% of texels by more than 0.01, {:.2}% by more than 0.05",
                deltas[deltas.len() - 1],
                deltas[deltas.len() * 99 / 100],
                share(0.01),
                share(0.05)
            );
            before = after;
        }
        let places = 3000;
        let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        let points: Vec<Vec3> = (0..places)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / places as f32;
                let r = (1.0 - y * y).sqrt();
                let a = golden * i as f32;
                Vec3::new(r * a.cos(), y, r * a.sin())
            })
            .collect();
        let threshold = settings.raining_rate;
        let mut was: Vec<bool> = points
            .iter()
            .map(|p| atmosphere.sample(*p).rain_rate >= threshold)
            .collect();
        // The candidates for what a player sees: the rain as it is shown now
        // (the cover where it rains, nothing where it does not) followed with
        // an attack and a release time, seconds, so rain builds in and dies
        // away rather than switching.
        let taus = [(4.0f32, 15.0f32), (5.0, 20.0), (8.0, 8.0)];
        let raw = |s: &pbd_core::atmosphere::Sample| {
            if s.rain_rate >= threshold {
                s.cover
            } else {
                0.0
            }
        };
        let first: Vec<f32> = points.iter().map(|p| raw(&atmosphere.sample(*p))).collect();
        let mut seen: Vec<Vec<f32>> = taus.iter().map(|_| first.clone()).collect();
        let mut seen_flips = vec![0usize; taus.len()];
        let mut seen_steps: Vec<Vec<f32>> = vec![Vec::new(); taus.len()];
        let (mut raw_sum, mut seen_sum) = (0.0f64, vec![0.0f64; taus.len()]);
        let mut changed_at: Vec<Option<u32>> = vec![None; places];
        let (mut wet_spells, mut dry_gaps) = (Vec::new(), Vec::new());
        let mut half_at: Vec<Option<u32>> = vec![None; places];
        let mut onset_at: Vec<Option<u32>> = vec![None; places];
        let (mut jumps, mut climb_in, mut climb_on) = (Vec::new(), Vec::new(), Vec::new());
        let minutes = 10;
        for step in 0..minutes * 60 {
            t += settings.dt_s as f64;
            atmosphere.step(Clock { seconds: t }.sun(), &[]);
            for (k, p) in points.iter().enumerate() {
                let s = atmosphere.sample(*p);
                if s.rain_rate < 0.5 * threshold {
                    half_at[k] = None;
                } else if half_at[k].is_none() {
                    half_at[k] = Some(step);
                }
                let target = raw(&s);
                raw_sum += f64::from(target);
                for (i, (attack, release)) in taus.iter().enumerate() {
                    let before = seen[i][k];
                    let tau = if target > before { attack } else { release };
                    let now = before + (target - before) * (1.0 - (-settings.dt_s / tau).exp());
                    seen_sum[i] += f64::from(now);
                    if (now > 0.05) != (before > 0.05) {
                        seen_flips[i] += 1;
                    }
                    if now > 0.0 || before > 0.0 {
                        seen_steps[i].push((now - before).abs());
                    }
                    seen[i][k] = now;
                }
                let raining = s.rain_rate >= threshold;
                if raining != was[k] {
                    if let Some(c) = changed_at[k] {
                        let length = (step - c) as f32 * settings.dt_s;
                        if raining {
                            dry_gaps.push(length);
                        } else {
                            wet_spells.push(length);
                        }
                    }
                    changed_at[k] = Some(step);
                    jumps.push(s.cover);
                    if raining {
                        if let Some(h) = half_at[k] {
                            climb_in.push((step - h) as f32 * settings.dt_s);
                        }
                        onset_at[k] = Some(step);
                    }
                    was[k] = raining;
                }
                if let Some(o) = onset_at[k]
                    && s.rain_rate >= 2.0 * threshold
                {
                    climb_on.push((step - o) as f32 * settings.dt_s);
                    onset_at[k] = None;
                }
                if !raining {
                    onset_at[k] = None;
                }
            }
        }
        let summary = |name: &str, mut v: Vec<f32>| {
            if v.is_empty() {
                eprintln!("{name}: none");
                return;
            }
            v.sort_by(f32::total_cmp);
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            eprintln!(
                "{name}: {} of them, mean {mean:.3}, median {:.3}, 10th percentile {:.3}, \
                 90th {:.3}, 99th {:.3}, largest {:.3}",
                v.len(),
                v[v.len() / 2],
                v[v.len() / 10],
                v[v.len() * 9 / 10],
                v[v.len() * 99 / 100],
                v[v.len() - 1]
            );
        };
        eprintln!(
            "{places} places over {minutes} minutes: rain starts or stops {:.2} times a place an hour",
            jumps.len() as f32 / places as f32 * 60.0 / minutes as f32
        );
        let flips = jumps.len();
        summary("the rain intensity a start or a stop jumps by", jumps);
        summary("seconds from half the raining rate to it", climb_in);
        summary("seconds from the raining rate to twice it", climb_on);
        let rained = changed_at.iter().filter(|c| c.is_some()).count();
        eprintln!(
            "{rained} of the places started or stopped raining at least once; each of those \
             changed {:.1} times in the {minutes} minutes",
            flips as f32 / rained.max(1) as f32
        );
        summary("seconds a rain lasts, start to stop", wet_spells);
        summary("seconds dry between two rains", dry_gaps);
        eprintln!(
            "the rain as it is shown now, averaged over every place and second: {:.4}",
            raw_sum / (places * minutes as usize * 60) as f64
        );
        for (i, (attack, release)) in taus.iter().enumerate() {
            eprintln!(
                "built in over {attack} s and let go over {release} s: the rain seen crosses \
                 0.05 {:.1} times a raining place in the {minutes} minutes; averaged over every \
                 place and second it is {:.4}",
                seen_flips[i] as f32 / rained.max(1) as f32,
                seen_sum[i] / (places * minutes as usize * 60) as f64
            );
            summary(
                "  how far the rain seen moves in one second",
                std::mem::take(&mut seen_steps[i]),
            );
        }
    }

    /// A measurement instrument for the `rain-matches-map` change: where the
    /// player stands in rain the map does not show. On the shipped settled
    /// climate, at 3,000 places every 10 s through ten minutes, the rain the
    /// player stands in (`weather::cloud_cell(..).rain`, what `sample_field`
    /// makes `Weather.rain`) against what the map draws there: the "Clouds
    /// and rain" layer's blue (`cloud_bytes` and `map_live.wgsl`: 0.55 of the
    /// smoothed mm/h over 8) and the RAIN overlay's (`overlay_rgba` at the
    /// map's 0.9). The layer's formula is the one the map drew before the
    /// change, written out here; the overlay is read as it now stands, so
    /// after the change its blue follows the rain seen. Run with
    /// `cargo test -p pbd-app --profile fast --lib map_rain_against_local -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn map_rain_against_local() {
        use pbd_core::overlay::Overlay;
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let start = 0.4 * pbd_core::daylight::DAY_S as f64;
        let air = Air::open(settings, terrain_config().seed, None, start);
        let mut atmosphere = (*air.now).clone();
        let places = 3000;
        let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        let points: Vec<Vec3> = (0..places)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / places as f32;
                let r = (1.0 - y * y).sqrt();
                let a = golden * i as f32;
                Vec3::new(r * a.cos(), y, r * a.sin())
            })
            .collect();
        // The owner's place, 2026-11-16: map 26.562S 14.111W, which is
        // `--at 26.562 -14.111` (the frame's latitude is the map's negated).
        let owner = pbd_core::geo::direction(pbd_core::geo::LatLon {
            lat: 26.562f32.to_radians(),
            lon: (-14.111f32).to_radians(),
        });
        let threshold_mmh = settings.raining_rate * 3600.0;
        let mut t = start;
        // (local rain, rain rate mm/h, layer alpha, overlay alpha, overlay blue)
        let mut raining: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
        let mut owner_rows = Vec::new();
        for step in 0..=600u32 {
            if step % 10 == 0 {
                for p in points.iter().chain(std::iter::once(&owner)) {
                    let cell = pbd_core::weather::cloud_cell(&atmosphere, *p);
                    if cell.precip != pbd_core::weather::Precip::Rain {
                        if p == &owner {
                            owner_rows.push((step, cell.rain, 0.0, 0.0, 0.0));
                        }
                        continue;
                    }
                    let s = atmosphere.sample(*p);
                    let mmh = s.rain_rate * 3600.0;
                    let layer =
                        0.55 * (smoothed(&atmosphere, *p).rain_rate * 3600.0 / 8.0).clamp(0.0, 1.0);
                    let rgba =
                        crate::overlay::overlay_rgba(Overlay::Rain, Overlay::Rain.texel(&s), 0.9);
                    let alpha = rgba[3] as f32 / 255.0;
                    let blue = alpha * (rgba[2] as f32 - rgba[0] as f32).max(0.0) / 255.0;
                    if p == &owner {
                        owner_rows.push((step, cell.rain, mmh, layer, blue));
                    } else {
                        raining.push((cell.rain, mmh, layer, alpha, blue));
                    }
                }
            }
            t += settings.dt_s as f64;
            atmosphere.step(Clock { seconds: t }.sun(), &[]);
        }
        let heavy: Vec<_> = raining.iter().filter(|r| r.0 >= 0.3).collect();
        let n = heavy.len().max(1) as f32;
        type Row = (f32, f32, f32, f32, f32);
        let share =
            |f: &dyn Fn(&&Row) -> bool| 100.0 * heavy.iter().filter(|r| f(r)).count() as f32 / n;
        eprintln!(
            "samples where the player stands in rain of 0.3 or more: {}",
            heavy.len()
        );
        eprintln!(
            "  rain rate under the raining threshold ({threshold_mmh:.2} mm/h), the rain lingering: {:.1}%",
            share(&|r| r.1 < threshold_mmh)
        );
        for (lo, hi) in [(0.0, 0.72), (0.72, 1.5), (1.5, 3.0), (3.0, 8.0), (8.0, 1e9)] {
            eprintln!(
                "  rain rate {lo}-{hi} mm/h: {:.1}%",
                share(&|r| r.1 >= lo && r.1 < hi)
            );
        }
        for floor in [0.05f32, 0.1, 0.2] {
            eprintln!(
                "  the clouds layer's blue under {floor}: {:.1}%; the overlay's blue under {floor}: {:.1}%",
                share(&|r| r.2 < floor),
                share(&|r| r.4 < floor)
            );
        }
        let mut sorted: Vec<f32> = heavy.iter().map(|r| r.1).collect();
        sorted.sort_by(f32::total_cmp);
        if !sorted.is_empty() {
            eprintln!(
                "  rain rate mm/h: 10th {:.2}, median {:.2}, 90th {:.2}",
                sorted[sorted.len() / 10],
                sorted[sorted.len() / 2],
                sorted[sorted.len() * 9 / 10]
            );
        }
        eprintln!(
            "the owner's place, every 10 s: step, local rain, mm/h, layer blue, overlay blue"
        );
        for row in owner_rows {
            eprintln!(
                "  {:4} {:.2} {:.2} {:.3} {:.3}",
                row.0, row.1, row.2, row.3, row.4
            );
        }
    }

    /// A measurement instrument for the `rain-matches-map` captures: moments,
    /// as a capture at `--time 22` with `--weather-at` builds them, when a
    /// place on land near the owner's (map 26.562S 14.111W) stands in rain
    /// seen of 0.5 or more while its rain rate is under the threshold, which
    /// is where the map drew no rain. Prints the first few as `--at` and
    /// `--weather-at` arguments. Run with
    /// `cargo test -p pbd-app --profile fast --lib rain_gap_near_owner -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn rain_gap_near_owner() {
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let clock = 22.0 / 24.0 * pbd_core::daylight::DAY_S as f64;
        let mut air = Air::open(settings, terrain_config().seed, None, clock);
        let mut found = 0;
        for step in 1..=900u32 {
            air.run(1, &[]);
            if step % 5 != 0 {
                continue;
            }
            for i in -12..=12 {
                for j in -12..=12 {
                    let (lat, lon) = (26.562 + i as f32 * 0.1, -14.111 + j as f32 * 0.1);
                    let p = pbd_core::geo::direction(pbd_core::geo::LatLon {
                        lat: lat.to_radians(),
                        lon: lon.to_radians(),
                    });
                    let s = air.now.sample(p);
                    let land = crate::planet::surface_height(p) > 2.0;
                    if land && !s.snow && s.rain_seen >= 0.5 && s.rain_rate < settings.raining_rate
                    {
                        eprintln!(
                            "--at {lat:.3} {lon:.3} --weather-at {step}: rain seen {:.2}, rate {:.2} mm/h",
                            s.rain_seen,
                            s.rain_rate * 3600.0
                        );
                        found += 1;
                        if found >= 12 {
                            return;
                        }
                    }
                }
            }
        }
    }

    /// A measurement instrument for the `rain-matches-map` captures: places
    /// on land where snow falls hard, as a capture at `--time 12` builds the
    /// weather, and the few nearest freezing where rain falls, printed as
    /// `--at` arguments with the air there. Run with
    /// `cargo test -p pbd-app --profile fast --lib snow_falling -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn snow_falling() {
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let clock = 12.0 / 24.0 * pbd_core::daylight::DAY_S as f64;
        let air = Air::open(settings, terrain_config().seed, None, clock);
        let (mut snow, mut rain) = (Vec::new(), Vec::new());
        for i in -85..=85 {
            for j in -180..180 {
                let (lat, lon) = (i as f32, j as f32);
                let p = pbd_core::geo::direction(pbd_core::geo::LatLon {
                    lat: lat.to_radians(),
                    lon: lon.to_radians(),
                });
                if crate::planet::surface_height(p) < 2.0 {
                    continue;
                }
                let s = air.now.sample(p);
                let falls = pbd_core::weather::shown_precipitation(&s);
                if falls < -0.6 {
                    snow.push((s.air_c, lat, lon, falls));
                } else if falls > 0.6 {
                    rain.push((s.air_c, lat, lon, falls));
                }
            }
        }
        // Snow a few degrees inside the freezing line, warmest first: clearly
        // snow, and near the rain.
        snow.retain(|s| s.0 < -2.0);
        snow.sort_by(|a, b| b.0.total_cmp(&a.0));
        rain.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (name, list) in [("snow", &snow), ("rain", &rain)] {
            for (air_c, lat, lon, falls) in list.iter().take(6) {
                eprintln!("{name}: --at {lat} {lon}: falls {falls:.2}, air {air_c:.1} C");
            }
        }
    }

    /// The feel near noon (the sun within 25 degrees of overhead) over
    /// `hours` hours of a new world's settled climate from 09:00: on
    /// equatorial desert (|lat| <= 15) and on temperate fields (35 to 55
    /// degrees), each sorted. `survival-mode` design, "Desert heat".
    fn noon_feels(hours: u32, print: bool) -> (Vec<f32>, Vec<f32>) {
        use pbd_core::planet_gen::{Biome, biome_at, surface_altitude};
        use pbd_core::survival::temperature::{Exposure, feel};
        let settings = pbd_core::atmosphere::AtmosphereSettings::default();
        let cfg = crate::survival::rules();
        let terrain = terrain_config();
        let day = pbd_core::daylight::DAY_S as f64;
        let mut air = Air::open(settings, terrain.seed, None, 9.0 / 24.0 * day);
        let steps_per_h = (day / 24.0 / f64::from(settings.dt_s)).round() as u32;
        let (mut desert, mut temperate) = (Vec::new(), Vec::new());
        for hour in 0..hours {
            let t = (9.0 + f64::from(hour)) / 24.0 * day;
            let sun = Clock { seconds: t }.sun();
            for i in -55..=55i32 {
                let band = match i.abs() {
                    0..=15 => Biome::Desert,
                    35..=55 => Biome::Fields,
                    _ => continue,
                };
                for j in -180..180 {
                    let p = pbd_core::geo::direction(pbd_core::geo::LatLon {
                        lat: (i as f32).to_radians(),
                        lon: (j as f32).to_radians(),
                    });
                    if p.dot(sun) < 25f32.to_radians().cos() {
                        continue;
                    }
                    let h = surface_altitude(terrain, p);
                    if h < terrain.sea_level_m + 2.0 || biome_at(terrain, p, h) != band {
                        continue;
                    }
                    let s = air.now.sample(p);
                    let mut e = Exposure::from_sample(&s);
                    e.desert = crate::survival::on_desert(p);
                    let f = feel(&cfg.body, &e);
                    if print && (desert.len() + temperate.len()) % 40 == 0 {
                        eprintln!(
                            "{band:?} --at {i} {j} hour {}: air {:.1} C, sun {:.0} W/m^2, humidity {:.2}, wind {:.1}, feel {f:.1} C",
                            (9 + hour) % 24,
                            s.air_c,
                            s.sunlight,
                            s.humidity,
                            s.wind.length()
                        );
                    }
                    if band == Biome::Desert {
                        desert.push(f);
                    } else {
                        temperate.push(f);
                    }
                }
            }
            air.run(steps_per_h, &[]);
        }
        desert.sort_by(f32::total_cmp);
        temperate.sort_by(f32::total_cmp);
        (desert, temperate)
    }

    fn median(v: &[f32]) -> f32 {
        v[v.len() / 2]
    }

    /// A measurement instrument for `survival-mode`'s desert heat (owner,
    /// 2026-12-02: "90 degrees should be reachable on a desert near the
    /// equator during the day time"): two days of noons. Run with
    /// `cargo test -p pbd-app --profile fast --lib equator_desert_noon -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn equator_desert_noon() {
        let (desert, temperate) = noon_feels(48, true);
        eprintln!(
            "equatorial desert near noon: {} samples, feel median {:.1} C, hottest {:.1} C; temperate fields: {} samples, median {:.1} C, hottest {:.1} C",
            desert.len(),
            median(&desert),
            desert[desert.len() - 1],
            temperate.len(),
            median(&temperate),
            temperate[temperate.len() - 1]
        );
    }

    /// An equatorial desert near noon feels 90 F (32.2 C) or more, where
    /// heat stroke can happen, and a temperate field near noon feels well
    /// below it (owner, 2026-12-02; `survival-mode` design, "Desert heat").
    #[test]
    fn an_equatorial_desert_noon_reaches_90_f_and_a_temperate_one_does_not() {
        let (desert, temperate) = noon_feels(8, false);
        assert!(desert.len() > 50 && temperate.len() > 50);
        let heat = crate::survival::rules().body.heat_strain.warm_from_c;
        assert!((heat - 32.2).abs() < 0.05, "heat stroke starts at 90 F");
        assert!(
            median(&desert) >= heat,
            "the desert noon's median feel {:.1} C is under 90 F",
            median(&desert)
        );
        assert!(
            median(&temperate) < heat - 6.0,
            "a temperate noon's median feel {:.1} C is not well under 90 F",
            median(&temperate)
        );
    }
}
