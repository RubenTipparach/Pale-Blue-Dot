//! The atmosphere and the ocean: two fluids on the planet's cells.
//!
//! One deterministic simulation is the source of cloud, rain, snow, wind,
//! ocean currents and lightning. The sun heats the ground (the sea slowly,
//! the land quickly); warm air lowers the pressure and air flows from high to
//! low, turned by the spin; the sea evaporates, the wind carries the vapour,
//! and where air converges and rises it condenses, releasing heat that makes
//! it rise harder; thick cloud rains; storms build charge and strike, and the
//! cold outflow under a strike lifts the air around it into the next storm.
//! The ocean is the same fluid on the sea cells, driven by the wind and walled
//! by the coasts.
//!
//! It is stepped at a fixed step in a fixed order, with no hash map and no
//! randomness but a hash of the cell and the step, so the same seed and the
//! same steps give the same state on a build and a platform. Across platforms
//! the maths library's last bits may differ, which is why a future server owns
//! the weather and sends it; the state is saved with the world.
//! See `openspec/changes/atmospheric-circulation`.

pub mod grid;
mod numeric;
mod ocean;
pub mod settings;
mod step;
mod storms;
#[cfg(test)]
mod tests;

use crate::planet_gen::{self, Biome, TerrainConfig};
use glam::Vec3;
pub use grid::Grid;
use grid::{weighted, weighted_vec};
pub use numeric::smoothstep;
pub use settings::AtmosphereSettings;
use std::sync::Arc;

/// A place a player is forcing a storm, with the slider's strength in 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forcing {
    pub direction: Vec3,
    pub strength: f32,
}

/// A lightning strike the renderer can draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Where it struck, a unit direction.
    pub direction: Vec3,
    /// The step it struck on.
    pub step: u64,
    /// How hard, 0..1: how far past the threshold the cell's charge was.
    pub strength: f32,
}

/// What the ground under each cell is. Fixed for a world: derived from the
/// terrain generator, which is a pure function of the seed.
#[derive(Clone, Debug)]
pub struct Surface {
    pub ocean: Vec<bool>,
    /// Height above sea level, metres (0 over the sea).
    pub elevation: Vec<f32>,
    /// Slope of that height, metres per metre, in the tangent plane.
    pub slope: Vec<Vec3>,
    /// How freely it gives up water: 1 over the sea, from the biome on land.
    pub wetness: Vec<f32>,
    pub albedo: Vec<f32>,
    pub heat_capacity: Vec<f32>,
    /// Whether the ground's top is snow (`planet_gen::top_material`): tundra,
    /// and land above the snow line. What falls on it is always snow.
    pub snowy: Vec<bool>,
}

/// Everything at one point, interpolated from the cells around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Cloud cover, 0..1.
    pub cover: f32,
    /// Condensed water in the column, kg/m^2.
    pub cloud: f32,
    /// How tall the cloud towers, 0..1 of the tallest.
    pub cloud_top: f32,
    /// Precipitation, kg/m^2/s (mm/s).
    pub rain_rate: f32,
    /// The rain a person sees here, 0..1: `Atmosphere::rain_seen`.
    pub rain_seen: f32,
    /// Whether that falls as snow: the AIR at the ground at or below
    /// freezing (`rain-matches-map`; the owner, 2026-11-16: "no rain in the
    /// cold regions, snow only please"). It was the ground's temperature,
    /// which a low sun warms past zero under freezing air, and 0.9% of all
    /// that fell was rain in air at or below 0 C.
    pub snow: bool,
    /// Surface wind and the cloud-level wind, m/s, tangent.
    pub wind: Vec3,
    pub upper: Vec3,
    /// Ocean current, m/s; zero over land.
    pub current: Vec3,
    /// Relative humidity at the surface, 0..1.
    pub humidity: f32,
    /// Sunlight reaching the ground, W/m^2.
    pub sunlight: f32,
    /// Surface temperature, deg C, at the ground's own height.
    pub temperature: f32,
    /// The air's temperature at the ground's own height, deg C: what decides
    /// whether what falls is snow (`snow`).
    pub air_c: f32,
    /// Optical depth of the column's cloud, for lighting it.
    pub optical_depth: f32,
    /// The wind the sea state has caught up with, m/s: the speed that sets
    /// the waves' height, lagging the wind by `sea_build_s`. Zero over land.
    pub sea: f32,
    /// How wet the ground is, 0..1 (`wildfire` design 2): raised by rain,
    /// dried by sun, warmth and dry air. One over the sea.
    pub ground_wet: f32,
}

#[derive(Clone, Debug)]
pub struct Atmosphere {
    /// The cells, shared: they never change, so a copy of the weather taken
    /// to step elsewhere copies only the state.
    pub grid: Arc<Grid>,
    pub settings: AtmosphereSettings,
    pub surface: Arc<Surface>,
    seed: u64,
    /// Steps taken since the world began.
    pub step: u64,
    // --- State, one entry per cell ---
    /// Pressure anomaly as geopotential, m^2/s^2.
    pub phi: Vec<f32>,
    /// Surface wind, m/s, tangent.
    pub wind: Vec<Vec3>,
    /// Air temperature, deg C.
    pub air_k: Vec<f32>,
    /// Ground temperature at sea level, deg C; over the sea, the sea surface.
    pub ground_k: Vec<f32>,
    /// Water vapour in the column, kg/m^2.
    pub vapour: Vec<f32>,
    /// Condensed water in the column, kg/m^2.
    pub cloud: Vec<f32>,
    /// Electrification, in units of the strike threshold.
    pub charge: Vec<f32>,
    /// Sea-surface height as geopotential, m^2/s^2; zero on land.
    pub eta: Vec<f32>,
    /// Surface current, m/s; zero on land.
    pub current: Vec<Vec3>,
    /// The wind speed the waves have caught up with, m/s; zero on land.
    pub sea: Vec<f32>,
    /// How wet the ground is, 0..1 (`wildfire` design 2): what the rain left
    /// and the sun has not dried. One over the sea and under lying snow.
    /// Saved after the thermostat; a state from before it restores at the
    /// biome's wetness (`surface.wetness`).
    pub ground_wet: Vec<f32>,
    /// How the ground wets and dries: `fire.ron`'s, held here and not in
    /// `settings`, which the shipped settled climates are matched against.
    pub wet_rates: crate::fire::GroundWetRates,
    /// The thermostat's integral: the part of the sun's trim a steady error
    /// has built up (`climate-balance` decision 4). Saved with the weather.
    pub trim_integral: f32,
    /// The thermostat's running averages of the planet's budget, W/m^2: the
    /// sunlight the ground would absorb at a trim of 1, and the clouds'
    /// returned longwave. Zero until the first step has set them. Saved.
    pub balance_absorbed: f32,
    pub balance_greenhouse: f32,
    // --- What the last step worked out, for sampling and drawing ---
    /// The trim the last step's sunlight was scaled by.
    pub sun_trim: f32,
    /// Precipitation, kg/m^2/s.
    pub rain_rate: Vec<f32>,
    /// Ascent out of the boundary layer, m/s.
    pub lift: Vec<f32>,
    /// Wind at cloud height, m/s.
    pub upper: Vec<Vec3>,
    /// Sunlight reaching the ground, W/m^2.
    pub sunlight: Vec<f32>,
    /// Strikes within the last `strike_keep_s`.
    pub strikes: Vec<Strike>,
    /// The rain a person standing in each cell sees, 0..1 (`smooth-weather`
    /// decision 1): the cover where the cell rains and nothing where it does
    /// not, followed after each step with `rain_rise_s` up and `rain_fall_s`
    /// down, so a burst of rain builds in and dies away rather than
    /// switching. Derived: never saved and never read by the physics.
    pub rain_seen: Vec<f32>,
    /// Whether the next step sets `rain_seen` to the rain as it stands rather
    /// than following it: a new or restored state has worked out no rain yet.
    rain_seen_fresh: bool,
    /// Ascent the weather slider drives this step, m/s, per cell. Input, not
    /// state: it is worked out afresh from the forcing every step, so it is
    /// not saved.
    forced: Vec<f32>,
    /// Variability finer than a cell, -1..1, refreshed now and then.
    mesoscale: Vec<f32>,
}

impl Atmosphere {
    /// A new world's atmosphere: at rest, at its latitude's climate, with the
    /// old stateless field's noise to break the symmetry. Not spun up; call
    /// `spin_up` for weather on the first frame.
    pub fn new(terrain: &TerrainConfig, settings: AtmosphereSettings, seed: u64) -> Self {
        let grid = Grid::new(settings.level, terrain.radius_m);
        // Version 11's swamps are left out of the weather (`swamps` decision
        // 7): the climate reads the ground version 10 makes.
        let surface = surface_of(&grid, &terrain.climate_ground(), &settings);
        let n = grid.len();
        let mut atmosphere = Atmosphere {
            seed,
            step: 0,
            phi: vec![0.0; n],
            wind: vec![Vec3::ZERO; n],
            air_k: vec![0.0; n],
            ground_k: vec![0.0; n],
            vapour: vec![0.0; n],
            cloud: vec![0.0; n],
            charge: vec![0.0; n],
            eta: vec![0.0; n],
            current: vec![Vec3::ZERO; n],
            sea: vec![0.0; n],
            ground_wet: vec![0.0; n],
            wet_rates: crate::fire::FireConfig::shipped().ground_wet,
            trim_integral: 0.0,
            balance_absorbed: 0.0,
            balance_greenhouse: 0.0,
            sun_trim: 1.0,
            rain_rate: vec![0.0; n],
            lift: vec![0.0; n],
            upper: vec![Vec3::ZERO; n],
            sunlight: vec![0.0; n],
            strikes: Vec::new(),
            rain_seen: vec![0.0; n],
            rain_seen_fresh: true,
            forced: vec![0.0; n],
            mesoscale: vec![0.0; n],
            grid: Arc::new(grid),
            settings,
            surface: Arc::new(surface),
        };
        let field = crate::weather::WeatherField::DEFAULT;
        for cell in 0..n {
            let c = atmosphere.grid.centre[cell];
            let climate = climate_k(&atmosphere.settings, c.y);
            // The old field's warm pockets, as a few kelvin of disturbance.
            let pocket = crate::weather::solar(&field, seed, c, 0.0) - 0.5;
            atmosphere.ground_k[cell] = climate + pocket * 4.0;
            atmosphere.air_k[cell] = atmosphere.ground_k[cell];
            let saturated = atmosphere.saturation(atmosphere.ground_k[cell]);
            atmosphere.vapour[cell] = saturated * 0.5 * atmosphere.surface.wetness[cell].max(0.3);
        }
        atmosphere.ground_wet = atmosphere.surface.wetness.clone();
        atmosphere.refresh_mesoscale();
        atmosphere
    }

    /// Run the weather for `spinup_s` so a new world opens on weather rather
    /// than on a planet at rest. `sun` gives the sun for a world time.
    pub fn spin_up(&mut self, mut sun: impl FnMut(f64) -> Vec3, start_seconds: f64) {
        let steps = (self.settings.spinup_s / self.settings.dt_s).ceil() as u64;
        for i in 0..steps {
            let t = start_seconds - (steps - i) as f64 * self.settings.dt_s as f64;
            self.step(sun(t), &[]);
        }
    }

    /// The world seed the strikes are hashed off.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// A column's saturated water, kg/m^2, at an air temperature.
    pub fn saturation(&self, k: f32) -> f32 {
        self.settings.saturation_kg * numeric::exp(self.settings.saturation_per_k * (k - 15.0))
    }

    /// Cover for a column's cloud water.
    pub fn cover_of(&self, cloud: f32) -> f32 {
        smoothstep(
            self.settings.cover_min_kg,
            self.settings.cover_full_kg,
            cloud,
        )
    }

    /// Cover that humid air makes without rising (Sundqvist 1989): none up to
    /// the critical humidity, all of it at saturation, and a square root
    /// between, so the cover comes on quickly once the air is humid enough.
    /// `sea` is the share of the place that is ocean, 0..1: the critical
    /// humidity runs from the land's to the sea's with it.
    pub fn humid_cover(&self, humidity: f32, sea: f32) -> f32 {
        let s = self.settings;
        let critical = s.humid_cover_rh_land
            + (s.humid_cover_rh - s.humid_cover_rh_land) * sea.clamp(0.0, 1.0);
        let dry = ((1.0 - humidity) / (1.0 - critical).max(1e-6)).clamp(0.0, 1.0);
        1.0 - dry.sqrt()
    }

    /// Relative humidity of a column, 0..1: its vapour over saturation at the
    /// air's temperature at the ground's height.
    pub fn humidity_of(&self, vapour: f32, air_k: f32, elevation: f32) -> f32 {
        (vapour / self.saturation(air_k - self.settings.lapse_k_per_m * elevation)).clamp(0.0, 1.0)
    }

    /// The cloud water that would show as `cover`: the inverse of `cover_of`
    /// taken straight, so a deck that humidity alone makes has the thickness
    /// its cover implies and shades what is under it.
    pub fn water_for_cover(&self, cover: f32) -> f32 {
        if cover <= 0.0 {
            return 0.0;
        }
        let s = self.settings;
        s.cover_min_kg + cover.clamp(0.0, 1.0) * (s.cover_full_kg - s.cover_min_kg)
    }

    /// Follow the rain a person sees toward each cell's rain after a step of
    /// `dt` seconds (`smooth-weather` decision 1): up with `rain_rise_s`, down
    /// with `rain_fall_s`. The first step of a new or restored state sets it.
    pub(super) fn follow_rain(&mut self, dt: f32) {
        let s = self.settings;
        let rise = 1.0 - numeric::exp(-dt / s.rain_rise_s);
        let fall = 1.0 - numeric::exp(-dt / s.rain_fall_s);
        for i in 0..self.grid.len() {
            let target = if self.rain_rate[i] >= s.raining_rate {
                self.cover(i)
            } else {
                0.0
            };
            let seen = self.rain_seen[i];
            self.rain_seen[i] = if self.rain_seen_fresh {
                target
            } else {
                let k = if target > seen { rise } else { fall };
                (seen + (target - seen) * k).clamp(0.0, 1.0)
            };
        }
        self.rain_seen_fresh = false;
    }

    /// A cell's cloud cover: the cover of the water condensed in it or of the
    /// humid air in it, whichever is more. The one answer the sunlight, the
    /// sample and the report all read.
    pub fn cover(&self, i: usize) -> f32 {
        let humidity = self.humidity_of(self.vapour[i], self.air_k[i], self.surface.elevation[i]);
        let sea = if self.surface.ocean[i] { 1.0 } else { 0.0 };
        self.cover_of(self.cloud[i])
            .max(self.humid_cover(humidity, sea))
    }

    /// Everything at a direction.
    pub fn sample(&self, direction: Vec3) -> Sample {
        let (cells, w) = self.grid.locate(direction);
        let cloud = weighted(&self.cloud, cells, w).max(0.0);
        let lift = weighted(&self.lift, cells, w).max(0.0);
        let air = weighted(&self.air_k, cells, w);
        let elevation = weighted(&self.surface.elevation, cells, w);
        let ground = weighted(&self.ground_k, cells, w) - self.settings.lapse_k_per_m * elevation;
        let air_c = air - self.settings.lapse_k_per_m * elevation;
        let vapour = weighted(&self.vapour, cells, w).max(0.0);
        let ocean_share: f32 = cells
            .iter()
            .zip(w)
            .map(|(&c, w)| {
                if self.surface.ocean[c as usize] {
                    w
                } else {
                    0.0
                }
            })
            .sum();
        let humidity = self.humidity_of(vapour, air, elevation);
        let humid = self.humid_cover(humidity, ocean_share);
        Sample {
            cover: self.cover_of(cloud).max(humid),
            cloud,
            cloud_top: self.cloud_top(cloud, lift),
            rain_rate: weighted(&self.rain_rate, cells, w).max(0.0),
            rain_seen: weighted(&self.rain_seen, cells, w).clamp(0.0, 1.0),
            // Snow in freezing air, and always over snow-covered ground,
            // whatever the air (owner, 2026-11-16: "if snow on the ground, no
            // rain, if snow biome, must snow not rain").
            snow: air_c <= 0.0
                || cells
                    .iter()
                    .zip(w)
                    .map(|(&c, w)| {
                        if self.surface.snowy[c as usize] {
                            w
                        } else {
                            0.0
                        }
                    })
                    .sum::<f32>()
                    > 0.5,
            wind: weighted_vec(&self.wind, cells, w),
            upper: weighted_vec(&self.upper, cells, w),
            current: if ocean_share > 0.5 {
                weighted_vec(&self.current, cells, w)
            } else {
                Vec3::ZERO
            },
            humidity,
            sunlight: weighted(&self.sunlight, cells, w).max(0.0),
            temperature: ground,
            air_c,
            optical_depth: cloud.max(self.water_for_cover(humid)) * 20.0,
            sea: if ocean_share > 0.5 {
                weighted(&self.sea, cells, w).max(0.0)
            } else {
                0.0
            },
            ground_wet: weighted(&self.ground_wet, cells, w).clamp(0.0, 1.0),
        }
    }

    /// How tall a cloud stands, 0..1: a thick column of rising air towers, a
    /// thin sheet over sinking air lies flat.
    pub fn cloud_top(&self, cloud: f32, lift: f32) -> f32 {
        let convective = smoothstep(0.0, 1.5, lift) * smoothstep(0.1, 0.8, cloud);
        0.3 + 0.7 * convective
    }

    /// The planet's mean surface temperature, deg C: the ground's, which is
    /// the sea surface over the sea, weighted by each cell's area over the
    /// whole surface, land and sea. Summed in cell order in `f64`, so it is the
    /// same on every run. What the thermostat holds.
    pub fn mean_surface_c(&self) -> f64 {
        self.grid.total(&self.ground_k) / self.grid.total_area()
    }

    /// Whether the last step's trim was held at one of its limits: the sign
    /// that the heat terms are badly off again, which the game logs.
    pub fn sun_trim_at_limit(&self) -> bool {
        self.settings.target_mean_c.is_some()
            && (self.sun_trim <= self.settings.sun_trim_min
                || self.sun_trim >= self.settings.sun_trim_max)
    }

    /// The clouds' net effect on the surface, W/m^2, averaged over the planet
    /// as the last step left it: the longwave they return less the sunlight
    /// they reflect that the ground would have absorbed. Earth's is about
    /// -20 (`climate-balance` decision 3).
    pub fn net_cloud_wm2(&self) -> f64 {
        let s = self.settings;
        let mut sum = 0.0f64;
        for i in 0..self.grid.len() {
            let cover = self.cover(i);
            let kept = 1.0 - s.cloud_albedo * cover;
            let clear = if kept > 1e-6 {
                self.sunlight[i] / kept
            } else {
                0.0
            };
            let reflected = clear * s.cloud_albedo * cover * (1.0 - self.surface.albedo[i]);
            sum += ((s.cloud_greenhouse * cover - reflected) * self.grid.area[i]) as f64;
        }
        sum / self.grid.total_area()
    }

    /// Total water in the air (vapour and cloud), kg, area-weighted.
    pub fn water_kg(&self) -> f64 {
        (0..self.grid.len())
            .map(|i| ((self.vapour[i] + self.cloud[i]) * self.grid.area[i]) as f64)
            .sum()
    }

    /// Bit-exact state for the save: the prognostic fields in a fixed order.
    pub fn to_bytes(&self) -> Vec<u8> {
        let n = self.grid.len();
        let mut out = Vec::with_capacity(16 + n * 4 * 15);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.settings.level.to_le_bytes());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&self.step.to_le_bytes());
        for field in self.scalars() {
            for v in field {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        for field in [&self.wind, &self.current] {
            for v in field {
                for x in v.to_array() {
                    out.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        for v in [
            self.trim_integral,
            self.balance_absorbed,
            self.balance_greenhouse,
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        // The ground's wetness, after everything older saves carry.
        for v in &self.ground_wet {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// Restore what `to_bytes` wrote, onto an atmosphere built for the same
    /// world and level. Refuses anything else, whole, leaving `self` as it was.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let n = self.grid.len();
        // A save from before the sea state (`PBDATM01`) has one scalar field
        // fewer; its sea is taken to have caught up with its wind. One from
        // before the thermostat (`PBDATM01` and `PBDATM02`) has no trim, and
        // starts with none built up; one from before its balance
        // (`PBDATM03`) has the integral alone, and its averages start afresh.
        // One from before the ground's wetness (`PBDATM04` and older) starts
        // it at the biome's wetness (`wildfire` design 2).
        let (scalars_saved, thermostat_saved, wet_saved) =
            match &bytes[..MAGIC.len().min(bytes.len())] {
                m if m == MAGIC => (SCALARS, 3, 1),
                m if m == MAGIC_V4 => (SCALARS, 3, 0),
                m if m == MAGIC_V3 => (SCALARS, 1, 0),
                m if m == MAGIC_V2 => (SCALARS, 0, 0),
                m if m == MAGIC_V1 => (SCALARS - 1, 0, 0),
                _ => return Err("weather state has an unknown header".into()),
            };
        let want =
            MAGIC.len() + 16 + n * 4 * (scalars_saved + 6 + wet_saved) + 4 * thermostat_saved;
        if bytes.len() != want {
            return Err(format!(
                "weather state is {} bytes, expected {want}",
                bytes.len()
            ));
        }
        let mut at = MAGIC.len();
        let word = |at: &mut usize| {
            let v = u32::from_le_bytes(bytes[*at..*at + 4].try_into().expect("four bytes"));
            *at += 4;
            v
        };
        if word(&mut at) != self.settings.level || word(&mut at) as usize != n {
            return Err("weather state is for another grid".into());
        }
        let step = u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"));
        at += 8;
        let mut floats = bytes[at..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        let mut read = |len: usize| -> Vec<f32> { (&mut floats).take(len).collect() };
        let scalars: Vec<Vec<f32>> = (0..scalars_saved).map(|_| read(n)).collect();
        let vectors: Vec<Vec<Vec3>> = (0..2)
            .map(|_| {
                read(n * 3)
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|c| Vec3::from_array(*c))
                    .collect()
            })
            .collect();
        let mut thermostat = read(thermostat_saved);
        thermostat.resize(3, 0.0);
        let wet = read(n * wet_saved);
        if scalars.iter().flatten().any(|v| !v.is_finite())
            || vectors.iter().flatten().any(|v| !v.is_finite())
            || thermostat.iter().any(|v| !v.is_finite())
            || wet.iter().any(|v| !v.is_finite())
        {
            return Err("weather state holds a non-finite value".into());
        }
        let mut scalars = scalars.into_iter();
        for field in [
            &mut self.phi,
            &mut self.air_k,
            &mut self.ground_k,
            &mut self.vapour,
            &mut self.cloud,
            &mut self.charge,
            &mut self.eta,
        ] {
            *field = scalars.next().expect("seven fields");
        }
        let mut vectors = vectors.into_iter();
        self.wind = vectors.next().expect("wind");
        self.current = vectors.next().expect("current");
        self.sea = match scalars.next() {
            Some(sea) => sea,
            None => self.settled_sea(),
        };
        [
            self.trim_integral,
            self.balance_absorbed,
            self.balance_greenhouse,
        ] = [thermostat[0], thermostat[1], thermostat[2]];
        self.ground_wet = if wet.len() == n {
            wet
        } else {
            self.surface.wetness.clone()
        };
        // The mesoscale noise is not saved: it is a function of the step it
        // was last refreshed at, so it is refreshed again as of that step.
        // The step refreshes it when it begins on a multiple of the period;
        // a new world refreshes it at step nought.
        let every = (self.settings.mesoscale_every_s / self.settings.dt_s).max(1.0) as u64;
        self.step = match step.checked_sub(1) {
            Some(last) => last - last % every,
            None => 0,
        };
        self.refresh_mesoscale();
        self.step = step;
        self.rain_seen_fresh = true;
        Ok(())
    }

    fn scalars(&self) -> [&Vec<f32>; SCALARS] {
        [
            &self.phi,
            &self.air_k,
            &self.ground_k,
            &self.vapour,
            &self.cloud,
            &self.charge,
            &self.eta,
            &self.sea,
        ]
    }

    /// The sea state a wind that has blown a long time raises: the wind's own
    /// speed over the sea, nothing over land.
    pub fn settled_sea(&self) -> Vec<f32> {
        (0..self.grid.len())
            .map(|i| {
                if self.surface.ocean[i] {
                    self.wind[i].length()
                } else {
                    0.0
                }
            })
            .collect()
    }
}

const MAGIC: &[u8; 8] = b"PBDATM05";
const MAGIC_V4: &[u8; 8] = b"PBDATM04";
const MAGIC_V3: &[u8; 8] = b"PBDATM03";
const MAGIC_V2: &[u8; 8] = b"PBDATM02";
const MAGIC_V1: &[u8; 8] = b"PBDATM01";
const SCALARS: usize = 8;

/// A latitude's rough year-round temperature at sea level, deg C, from the
/// sine of the latitude: where a new world's weather starts, and where a cell
/// the guard resets goes back to. With no thermostat it is the old
/// `28 - 45 sin^2`. With one, it keeps that equator, 28 C, which the fish's
/// temperature windows were set on, and averages the target over the sphere
/// (the mean of `sin^2` over a sphere is a third), so a new world starts at
/// the temperature the sun will hold it at: for 15 C its poles are -11 C
/// (`climate-balance` decision 4, revised).
fn climate_k(settings: &AtmosphereSettings, sin_latitude: f32) -> f32 {
    const EQUATOR_C: f32 = 28.0;
    let Some(mean) = settings.target_mean_c else {
        return EQUATOR_C - 45.0 * sin_latitude * sin_latitude;
    };
    // The drop from the equator to the pole that puts the sphere's mean at
    // the target, never a pole warmer than the equator.
    let drop = (3.0 * (EQUATOR_C - mean)).max(0.0);
    EQUATOR_C - drop * sin_latitude * sin_latitude
}

fn surface_of(grid: &Grid, terrain: &TerrainConfig, settings: &AtmosphereSettings) -> Surface {
    let n = grid.len();
    let mut surface = Surface {
        ocean: Vec::with_capacity(n),
        elevation: Vec::with_capacity(n),
        slope: vec![Vec3::ZERO; n],
        wetness: Vec::with_capacity(n),
        albedo: Vec::with_capacity(n),
        heat_capacity: Vec::with_capacity(n),
        snowy: Vec::with_capacity(n),
    };
    for &c in &grid.centre {
        let height = planet_gen::surface_altitude(terrain, c);
        let ocean = height < terrain.sea_level_m;
        let biome = planet_gen::biome_at(terrain, c, height);
        let (wetness, albedo) = match biome {
            Biome::Ocean => (1.0, settings.ocean_albedo),
            Biome::Swamp => (1.0, settings.land_albedo),
            Biome::Jungle => (0.9, settings.land_albedo * 0.8),
            Biome::Beach => (0.7, settings.land_albedo * 1.2),
            Biome::Fields => (0.6, settings.land_albedo),
            Biome::Mountains => (0.3, settings.land_albedo * 1.2),
            Biome::Tundra => (0.3, settings.snow_albedo),
            Biome::Desert => (0.1, settings.land_albedo * 1.4),
        };
        surface.ocean.push(ocean);
        surface
            .elevation
            .push((height - terrain.sea_level_m).max(0.0));
        surface.wetness.push(if ocean { 1.0 } else { wetness });
        surface.albedo.push(if ocean {
            settings.ocean_albedo
        } else {
            albedo.min(1.0)
        });
        surface.heat_capacity.push(if ocean {
            settings.ocean_heat_capacity
        } else {
            settings.land_heat_capacity
        });
        surface.snowy.push(
            !ocean
                && planet_gen::top_material(terrain, c, height) == crate::terrain::Material::Snow,
        );
    }
    for cell in 0..n {
        surface.slope[cell] = grid.gradient(&surface.elevation, cell, |_| false);
    }
    surface
}
