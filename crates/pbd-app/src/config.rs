//! Tunable look values, loaded from `assets/config/*.ron` at startup.
//!
//! The Rust `Default` impls are the one source of defaults. A shipped file is
//! the same set written out so a designer can turn a knob without a compiler;
//! `#[serde(default)]` means a missing field inherits the code default and a
//! present zero is zero, which is the explicit-optional rule in `CLAUDE.md`
//! rather than Tenebris's zero sentinel. Unknown fields are an error, because a
//! misspelled knob that silently does nothing is the failure that cost Tenebris
//! a week on white dock lights. Units are in the field docs.
//!
//! Loading is a startup read, not a Bevy `AssetLoader`; hot reload is the
//! `per-body-rendering` change's job and lands with the per-body files.

use bevy::{prelude::*, render::extract_resource::ExtractResource};
use serde::{Deserialize, de::DeserializeOwned};
use std::path::PathBuf;

/// The shipped `assets/config` directory, resolved the same way the desktop
/// app resolves its asset root.
pub fn config_dir() -> PathBuf {
    crate::paths::assets_dir().join("config")
}

/// Read `assets/config/<name>.ron`, or fall back to the code defaults when the
/// file is absent. A file that exists and fails to parse or validate is a
/// startup error with the path in it, never a silently default planet.
fn load<T: DeserializeOwned + Default + Validated>(name: &str) -> T {
    let path = config_dir().join(format!("{name}.ron"));
    let value: T = match std::fs::read_to_string(&path) {
        Ok(text) => {
            ron::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        }
        Err(_) => {
            warn!("{} not found; using built-in defaults", path.display());
            T::default()
        }
    };
    value
        .validate()
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    value
}

/// Every config type says what a legal value is; loading refuses the rest.
pub trait Validated {
    fn validate(&self) -> Result<(), String>;
}

fn finite(name: &str, values: &[f32]) -> Result<(), String> {
    values
        .iter()
        .all(|v| v.is_finite())
        .then_some(())
        .ok_or_else(|| format!("{name} must be finite"))
}

fn unit(name: &str, value: f32) -> Result<(), String> {
    (0.0..=1.0)
        .contains(&value)
        .then_some(())
        .ok_or_else(|| format!("{name} must be within 0..=1, got {value}"))
}

fn non_negative(name: &str, values: &[f32]) -> Result<(), String> {
    finite(name, values)?;
    values
        .iter()
        .all(|v| *v >= 0.0)
        .then_some(())
        .ok_or_else(|| format!("{name} must not be negative"))
}

fn positive(name: &str, values: &[f32]) -> Result<(), String> {
    finite(name, values)?;
    values
        .iter()
        .all(|v| *v > 0.0)
        .then_some(())
        .ok_or_else(|| format!("{name} must be greater than zero"))
}

/// The water cap pass and the composite's underwater terms. Names follow
/// Tenebris's `water.yaml` so the two can be read side by side.
#[derive(Resource, Clone, Debug, PartialEq, Deserialize, ExtractResource)]
#[serde(default, deny_unknown_fields)]
pub struct WaterSettings {
    /// Multiplier on elapsed seconds for every wave term.
    pub time_scale: f32,
    /// How far the sheet sits below the sea-level radius, metres, so a beach at
    /// sea level stands clear of the swell the way Tenebris's does.
    pub depth_offset_m: f32,
    /// The sea's surface: the table the water cap draws and the hulls float
    /// on (`pbd_core::sea`).
    pub sea: pbd_core::sea::SeaSettings,
    /// fbm sample scale, cells per metre.
    pub ripple_scale: f32,
    /// fbm time multiplier.
    pub ripple_speed: f32,
    /// How far the fbm gradient bends the normal.
    pub wave_steepness: f32,
    /// Cap on the tangent gradient length before it bends the normal.
    pub slope_max: f32,
    /// Screen-space refraction strength.
    pub refract_amount: f32,
    /// Maximum refraction offset, in screen UV.
    pub refract_max_uv: f32,
    /// Longest optical path through water, metres, used where scene depth is
    /// sky.
    pub max_path_m: f32,
    /// RGB absorption per metre: the VIEW's path through water.
    pub absorption_per_m: [f32; 3],
    /// RGB downwelling per metre: daylight ARRIVING at a depth, which lights
    /// the seabed and the water round the eye and sets the depth zones
    /// (`pbd_core::ocean`, `ocean-environments` design B2).
    pub downwell_per_m: [f32; 3],
    /// Turbidity per metre toward the water's own colour, by environment
    /// (`ocean-environments` design B3).
    pub turbidity: pbd_core::ocean::Turbidity,
    /// Caustics on sunlit seabed: strength (zero: none), the web's cell, m,
    /// and the depth they are gone by, m.
    pub caustics: f32,
    pub caustic_cell_m: f32,
    pub caustic_fade_m: f32,
    /// Light shafts seen from under the water by day: strength (zero: none)
    /// and how far along the view they are gathered, m.
    pub shafts: f32,
    pub shaft_reach_m: f32,
    /// Marine snow round the eye: strength (zero: none), the depth it starts
    /// showing from, m, and its own faint glow, linear.
    pub snow: f32,
    pub snow_from_m: f32,
    pub snow_glow: f32,
    /// Spray and streaked foam from this wind at the sea up, m/s (a gale),
    /// and how strong they are at twice it (zero: none).
    pub spray_from_mps: f32,
    pub spray: f32,
    /// The deep water's albedo, linear RGB: what it gives back of the light
    /// that reaches it (`water-lit`). Real deep sea returns a few percent of
    /// the blue; from above its colour is mostly the sky it mirrors.
    pub deep_color: [f32; 3],
    /// The shallows' albedo, linear RGB, easing to `deep_color` over
    /// `shallow_depth_m` of water under the pixel.
    pub shallow_color: [f32; 3],
    /// Water depth at which the shallows' colour has become the deep's, m.
    pub shallow_depth_m: f32,
    /// Fresnel floor for grazing reflection, 0..1: how much of the sky the
    /// far sea carries.
    pub sky_horizon_strength: f32,
    pub foam_crest_lo: f32,
    pub foam_crest_hi: f32,
    pub foam_crest_weight: f32,
    pub foam_slope_lo: f32,
    pub foam_slope_hi: f32,
    pub foam_slope_weight: f32,
    /// Overall foam mix, 0..1.
    pub foam_intensity: f32,
    pub foam_color: [f32; 3],
    pub specular_intensity: f32,
    /// Blinn-Phong exponent.
    pub specular_power: f32,
    /// Multiplier on the specular highlight, linear RGB.
    pub sun_tint: [f32; 3],
    /// Ceiling on the distance-fog mix so far water never fully becomes sky.
    pub fog_max: f32,
    /// Rain ripple cells per metre on the surface.
    pub rain_ripple_scale: f32,
    /// Push of the rain ripple gradient into the wave gradient.
    pub rain_ripple_strength: f32,
    /// Underwater screen distortion amplitude, screen UV.
    pub underwater_distortion: f32,
    /// Depth-blur blend while the lens is wet, 0..1.
    pub wet_blur: f32,
    /// Half-width of the straddling band around the sea surface under the
    /// camera, metres.
    pub partial_band_m: f32,
    /// Seconds the lens stays wet after surfacing.
    pub emerge_dry_s: f32,
    /// Radial scroll speed of the wave field on vertical water faces.
    pub flow_uv_speed_falling: f32,
    /// Retired (`no-tides`): the sea's tide range, which an older
    /// `water.ron` still names. Read and thrown away, so such a file still
    /// loads; nothing reads it.
    #[serde(rename = "tide_range_m")]
    retired_tide_range_m: serde::de::IgnoredAny,
    /// How fast the wave normal and crest foam fade as the fbm's features fall
    /// under a pixel: the gradient is scaled by `1 / (1 + footprint * fade)`
    /// where footprint is the per-pixel change of the noise coordinate. Zero
    /// is Tenebris exactly, which sparkles from altitude.
    pub detail_fade: f32,
    /// The look of a fall: its mist, spray, droplets and bubbles, the pool's
    /// churn, ripples and outward flow, the speed-up down its face and its
    /// glassy lip (`water-flow` 6.6, mockup M35 approved 2026-11-16).
    pub falls: FallLook,
    /// White water on fast water (`rivers-reach-the-sea` design 10.3).
    pub rapids: RapidsLook,
}

/// White water on a fast flowing top (`rivers-reach-the-sea` design 10.3):
/// streaks of the fall froth's noise along the flow, as much as the top's
/// streaming speed is over `from_mps`, all of `weight` by `full_mps`. The
/// mesher streams a flowing top at 0.56 to 2.4 m/s (`water_flow::PAN_K`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RapidsLook {
    /// The most white a fast top takes, 0..1; zero turns it off.
    pub weight: f32,
    /// The speed it starts at, m/s.
    pub from_mps: f32,
    /// The speed it is full by, m/s, over `from_mps`.
    pub full_mps: f32,
}

impl Default for RapidsLook {
    fn default() -> Self {
        Self {
            weight: 0.55,
            from_mps: 1.0,
            full_mps: 2.2,
        }
    }
}

impl Validated for RapidsLook {
    fn validate(&self) -> Result<(), String> {
        unit("rapids.weight", self.weight)?;
        non_negative("rapids", &[self.from_mps, self.full_mps])?;
        (self.full_mps > self.from_mps)
            .then_some(())
            .ok_or_else(|| "rapids.full_mps must be over rapids.from_mps".to_string())
    }
}

/// Which rule sizes a fall's splash (`water-flow` "Mist on every fall").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum MistRule {
    /// By the metres the water drops, with a floor, on the fall's open side.
    #[default]
    Proposed,
    /// By whole falling layers, all round the foot (the look before M35).
    Layers,
}

/// A fall's look, M35's New tab (`docs/mockups/waterfall-mist/mist.js`, `S`
/// in `PBDMist`), its defaults the mockup's. A zero turns a part off.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FallLook {
    /// Which rule sizes the splash.
    pub rule: MistRule,
    /// Smooth (true) or pixelated (false) puffs, drops and bubbles.
    pub smooth: bool,
    /// The mist puffs' opacity, a multiplier on the sheet's alpha.
    pub mist_opacity: f32,
    /// The mist puffs' count, a multiplier.
    pub mist_amount: f32,
    /// The mist puffs' and fall droplets' size, a multiplier.
    pub mist_size: f32,
    /// The soft fade of a puff against the ground, a wall or the water
    /// behind it, m (zero: a hard edge).
    pub wall_blend_m: f32,
    /// The fall droplets' count, a multiplier.
    pub droplets: f32,
    /// The bubbles' count under the foot, a multiplier (0 to 2).
    pub bubbles: f32,
    /// The aerated teal over the foot, a multiplier.
    pub teal_churn: f32,
    /// The aerated water's colour, linear.
    pub aer_color: [f32; 3],
    /// The speed-up down a fall's face: g = 3 m/s^2 times this (zero: one
    /// speed from lip to foot).
    pub fall_speed_up: f32,
    /// The fastest a fall's face moves, m/s.
    pub fall_speed_max_mps: f32,
    /// The foot's ripples: their height (zero: none), the metres between
    /// rings and how far out they reach, m.
    pub ripple_height: f32,
    pub ripple_length_m: f32,
    pub ripple_reach_m: f32,
    /// The foot's ripples need depth (owner, 2026-11-17: "this water is too
    /// shallow for ripples"): none where the pool under the foot is this
    /// deep or less, m, fading in (smoothstep) to full at
    /// `ripple_depth_full_m`. The landing cell under a fall is drawn full, so
    /// one layer of water reads 1 m.
    pub ripple_depth_none_m: f32,
    pub ripple_depth_full_m: f32,
    /// The mist scales with the fall's size (owner, 2026-11-17: "the mist
    /// should be 50% at this size"): the puffs' opacity is this share at a
    /// drop `D` of `mist_small_drop_m` or less, rising (smoothstep) to the
    /// approved look at `mist_full_drop_m` and over. Proposed rule only.
    pub mist_small_scale: f32,
    /// No mist at all on a drop `D` under this, m (owner, 2026-11-17:
    /// "actually no steam/mist at all for drops that are less than 1 block
    /// height"): none emitted. A fall crossing it fades its mist in or out
    /// over `splash_fade_s`, in time.
    pub mist_none_below_m: f32,
    /// And fewer particles on a small fall (owner, 2026-11-17: "less
    /// particles for these shallow drops too"): the count of mist puffs,
    /// spray drops, fall droplets and bubbles is this share at the small
    /// drop, by the same ramp. Proposed rule only.
    pub particles_small_scale: f32,
    pub mist_small_drop_m: f32,
    pub mist_full_drop_m: f32,
    /// The pool's flow away from the foot, a multiplier on its speed (zero:
    /// none), and how far out it reaches, m.
    pub pool_flow: f32,
    pub pool_flow_reach_m: f32,
    /// The glassy lip (false: the froth up to the edge).
    pub glassy: bool,
    /// Glassy: smooth over this far before the edge, m; glassy this far over
    /// it, m; the froth filled in by this far down, m.
    pub glass_top_m: f32,
    pub glass_face_m: f32,
    pub froth_fill_m: f32,
    /// Glassy: how much of the water's own green the smooth sheet shows, 0..1.
    pub glass_tint: f32,
    /// Glassy: the light a rounded lip would catch (zero: none).
    pub edge_highlight: f32,
    /// How far from the eye a fall's splash is drawn, m, and the seconds it
    /// fades in or out over on crossing that reach (a fade in time, never by
    /// distance).
    pub splash_reach_m: f32,
    pub splash_fade_s: f32,
}

impl Default for FallLook {
    fn default() -> Self {
        Self {
            rule: MistRule::Proposed,
            smooth: true,
            mist_opacity: 2.0,
            mist_amount: 1.0,
            mist_size: 1.65,
            wall_blend_m: 1.2,
            droplets: 1.0,
            bubbles: 1.0,
            teal_churn: 1.0,
            aer_color: [0.16, 0.50, 0.46],
            fall_speed_up: 2.0,
            fall_speed_max_mps: 8.0,
            ripple_height: 0.5,
            ripple_length_m: 0.9,
            ripple_reach_m: 6.0,
            ripple_depth_none_m: 1.0,
            ripple_depth_full_m: 2.0,
            mist_small_scale: 0.5,
            particles_small_scale: 0.35,
            mist_none_below_m: 1.0,
            mist_small_drop_m: 1.5,
            mist_full_drop_m: 4.0,
            pool_flow: 0.1,
            pool_flow_reach_m: 6.0,
            glassy: true,
            glass_top_m: 0.70,
            glass_face_m: 0.50,
            froth_fill_m: 2.25,
            glass_tint: 0.25,
            edge_highlight: 0.0,
            splash_reach_m: 140.0,
            splash_fade_s: 0.6,
        }
    }
}

impl Validated for FallLook {
    fn validate(&self) -> Result<(), String> {
        let s = self;
        non_negative(
            "falls",
            &[
                s.mist_opacity,
                s.mist_amount,
                s.mist_size,
                s.wall_blend_m,
                s.droplets,
                s.teal_churn,
                s.fall_speed_up,
                s.ripple_height,
                s.ripple_depth_none_m,
                s.mist_small_drop_m,
                s.mist_none_below_m,
                s.pool_flow,
                s.edge_highlight,
            ],
        )?;
        non_negative("falls.aer_color", &s.aer_color)?;
        positive(
            "falls lengths",
            &[
                s.fall_speed_max_mps,
                s.ripple_length_m,
                s.ripple_reach_m,
                s.pool_flow_reach_m,
                s.glass_top_m,
                s.glass_face_m,
                s.froth_fill_m,
                s.splash_reach_m,
                s.splash_fade_s,
            ],
        )?;
        unit("falls.glass_tint", s.glass_tint)?;
        unit("falls.mist_small_scale", s.mist_small_scale)?;
        unit("falls.particles_small_scale", s.particles_small_scale)?;
        (s.ripple_depth_full_m > s.ripple_depth_none_m)
            .then_some(())
            .ok_or_else(|| {
                format!(
                    "falls.ripple_depth_full_m ({}) must exceed ripple_depth_none_m ({})",
                    s.ripple_depth_full_m, s.ripple_depth_none_m
                )
            })?;
        (s.mist_full_drop_m > s.mist_small_drop_m)
            .then_some(())
            .ok_or_else(|| {
                format!(
                    "falls.mist_full_drop_m ({}) must exceed mist_small_drop_m ({})",
                    s.mist_full_drop_m, s.mist_small_drop_m
                )
            })?;
        (s.bubbles.is_finite() && (0.0..=2.0).contains(&s.bubbles))
            .then_some(())
            .ok_or_else(|| format!("falls.bubbles must be within 0..=2, got {}", s.bubbles))?;
        Ok(())
    }
}

impl Default for WaterSettings {
    fn default() -> Self {
        Self {
            time_scale: 0.75,
            depth_offset_m: 0.5,
            sea: pbd_core::sea::SeaSettings::default(),
            ripple_scale: 1.5,
            ripple_speed: 1.0,
            wave_steepness: 0.45,
            slope_max: 0.7,
            refract_amount: 0.04,
            refract_max_uv: 0.03,
            max_path_m: 200.0,
            absorption_per_m: [0.32, 0.035, 0.012],
            downwell_per_m: pbd_core::ocean::OCEAN_DOWNWELL_PER_M,
            turbidity: pbd_core::ocean::Turbidity::default(),
            caustics: 3.0,
            caustic_cell_m: 4.0,
            caustic_fade_m: 30.0,
            shafts: 0.6,
            shaft_reach_m: 40.0,
            snow: 1.0,
            snow_from_m: 15.0,
            snow_glow: 0.006,
            spray_from_mps: 17.0,
            spray: 0.6,
            deep_color: [0.004, 0.018, 0.040],
            shallow_color: [0.020, 0.090, 0.075],
            shallow_depth_m: 14.0,
            sky_horizon_strength: 0.7,
            foam_crest_lo: 0.35,
            foam_crest_hi: 0.60,
            foam_crest_weight: 0.55,
            foam_slope_lo: 0.50,
            foam_slope_hi: 1.20,
            foam_slope_weight: 0.26,
            foam_intensity: 0.10,
            foam_color: [0.95, 0.97, 1.00],
            specular_intensity: 0.06,
            specular_power: 140.0,
            sun_tint: [1.10, 1.15, 1.20],
            fog_max: 0.82,
            rain_ripple_scale: 3.0,
            rain_ripple_strength: 6.0,
            underwater_distortion: 0.0015,
            wet_blur: 0.02,
            partial_band_m: 0.8,
            emerge_dry_s: 2.6,
            flow_uv_speed_falling: 1.0,
            retired_tide_range_m: serde::de::IgnoredAny,
            detail_fade: 4.0,
            falls: FallLook::default(),
            rapids: RapidsLook::default(),
        }
    }
}

impl Validated for WaterSettings {
    fn validate(&self) -> Result<(), String> {
        let s = self;
        non_negative(
            "water scalars",
            &[
                s.time_scale,
                s.depth_offset_m,
                s.ripple_scale,
                s.ripple_speed,
                s.wave_steepness,
                s.slope_max,
                s.refract_amount,
                s.refract_max_uv,
                s.max_path_m,
                s.foam_crest_lo,
                s.foam_crest_hi,
                s.foam_slope_lo,
                s.foam_slope_hi,
                s.specular_intensity,
                s.specular_power,
                s.rain_ripple_scale,
                s.rain_ripple_strength,
                s.underwater_distortion,
                s.partial_band_m,
                s.emerge_dry_s,
                s.flow_uv_speed_falling,
                s.detail_fade,
            ],
        )?;
        s.sea.validate()?;
        s.rapids.validate()?;
        non_negative("absorption_per_m", &s.absorption_per_m)?;
        non_negative("downwell_per_m", &s.downwell_per_m)?;
        s.turbidity.validate()?;
        s.falls.validate()?;
        non_negative(
            "under water",
            &[
                s.caustics,
                s.caustic_fade_m,
                s.shafts,
                s.shaft_reach_m,
                s.snow,
                s.snow_from_m,
                s.snow_glow,
                s.spray_from_mps,
                s.spray,
            ],
        )?;
        (s.caustic_cell_m.is_finite() && s.caustic_cell_m > 0.0)
            .then_some(())
            .ok_or("caustic_cell_m must be a positive size")?;
        non_negative("deep_color", &s.deep_color)?;
        non_negative("shallow_color", &s.shallow_color)?;
        (s.shallow_depth_m.is_finite() && s.shallow_depth_m > 0.0)
            .then_some(())
            .ok_or("shallow_depth_m must be a positive depth")?;
        non_negative("foam_color", &s.foam_color)?;
        non_negative("sun_tint", &s.sun_tint)?;
        for (name, value) in [
            ("sky_horizon_strength", s.sky_horizon_strength),
            ("foam_crest_weight", s.foam_crest_weight),
            ("foam_slope_weight", s.foam_slope_weight),
            ("foam_intensity", s.foam_intensity),
            ("fog_max", s.fog_max),
            ("wet_blur", s.wet_blur),
        ] {
            unit(name, value)?;
        }
        (s.fog_max < 1.0)
            .then_some(())
            .ok_or("fog_max must stay below 1 so far water never becomes sky")?;
        (s.specular_power >= 1.0)
            .then_some(())
            .ok_or("specular_power must be at least 1")?;
        Ok(())
    }
}

/// Which renderer draws the cloud layer (`cloud-puffs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum CloudRenderer {
    /// One lit billboard a puff, laid out by the weather.
    #[default]
    Puffs,
    /// The ray march through the layer (`cloud-lighting`, `cloud-budget`).
    March,
}

impl CloudRenderer {
    /// The configured renderer, unless `PBD_CLOUD_RENDERER` names one: a
    /// pricing instrument, so one build flies both in an A/B.
    pub fn resolved(self) -> Self {
        match std::env::var("PBD_CLOUD_RENDERER").as_deref() {
            Ok("march") => CloudRenderer::March,
            Ok("puffs") => CloudRenderer::Puffs,
            _ => self,
        }
    }
}

/// Which renderer draws the rain seen from under the cloud base
/// (`rain-shells`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum RainRenderer {
    /// The volume marched per pixel (`storm`).
    #[default]
    Volume,
    /// Streaks on a few cylinders round the eye, nothing marched.
    Shells,
}

impl RainRenderer {
    /// The configured renderer, unless `PBD_RAIN_RENDERER` names one: a
    /// pricing instrument, so one build flies both in an A/B.
    pub fn resolved(self) -> Self {
        match std::env::var("PBD_RAIN_RENDERER").as_deref() {
            Ok("volume") => RainRenderer::Volume,
            Ok("shells") => RainRenderer::Shells,
            _ => self,
        }
    }
}

/// Rain, and what it does to the lens, the ground and the air. Names follow
/// Tenebris's `weather.yaml`.
#[derive(Resource, Clone, Debug, PartialEq, Deserialize, ExtractResource)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherSettings {
    /// Seconds for ground wetness to follow the rain intensity (e-fold).
    pub wet_fade_tau_s: f32,
    /// Seconds (e-fold) for the water that falls to give way to snow, and
    /// back, where what falls changes between rain and snow: the lens drops,
    /// the puddle rings, the rain fog and the wet sheen ease out rather than
    /// switching (`rain-matches-map`).
    pub snow_switch_s: f32,
    /// The wind a craft feels: the atmosphere's wind sheared with height and
    /// gusting (`pbd_core::wind`).
    pub gusts: pbd_core::wind::GustSettings,

    // ---- Where it rains, and how hard, is the simulated atmosphere's
    // (`atmosphere.ron`); these are how rain LOOKS.
    /// Streak fall speed, metres per second.
    pub rain_fall_mps: f32,
    /// Streak half-width, metres.
    pub rain_width_m: f32,
    /// Streak length, metres.
    pub rain_streak_m: f32,
    /// Streak colour, display (sRGB) RGB as Tenebris authored it.
    pub rain_color: [f32; 3],
    /// Snow: fall speed (m/s), flake half-size (m), sideways sway (m), and
    /// colour (display sRGB). Tenebris's snow falls at 3 m/s.
    pub snow_fall_mps: f32,
    pub snow_size_m: f32,
    pub snow_sway_m: f32,
    pub snow_color: [f32; 3],
    /// How many more flakes than streaks the near shower draws in snow.
    pub snow_density: f32,
    /// Flake opacity at the camera and at the edge of the shower disk.
    pub snow_alpha_near: f32,
    pub snow_alpha_far: f32,
    /// Streak alpha at the camera and at the edge of the shower disk.
    pub rain_alpha_near: f32,
    pub rain_alpha_far: f32,
    /// Radius of the near shower disk around the camera, metres.
    pub shower_radius_m: f32,
    /// Height streaks fall through above the surface, metres.
    pub shower_column_m: f32,
    /// Streaks at full intensity.
    pub shower_max_streaks: u32,
    /// Lens droplet coverage (below 1 culls, above 1 stacks layers).
    pub rain_lens_density: f32,
    /// How far a lens drop bends what is behind it toward its centre
    /// (`lens-drop-refraction`): at its middle, this share of a pixel's
    /// distance from the centre, and none at its rim, for every size of drop.
    /// Below 1 a drop is an upright magnifier (0.5 doubles its middle); up
    /// to 2 it inverts within its outline. 0..=2, so no sample leaves its drop.
    pub rain_lens_bend: f32,
    /// How much of the light a lens drop loses at its edge, where its alpha
    /// passes a half (`lens-drop-refraction`), 0..=1: what shows a drop
    /// against a flat sky. 0 draws no edge.
    pub rain_lens_rim: f32,
    /// How much of the sky's mean light a lens drop gathers on the lower part
    /// of its edge (`lens-drop-refraction`), a gain, not negative: the bright
    /// underside of a drop on glass, what shows it over dark ground. A lens
    /// gathers light, so it may pass 1. 0 draws none.
    pub rain_lens_glint: f32,
    /// Lens droplet animation speed.
    pub rain_lens_speed: f32,
    /// Lens droplet grid frequency: higher is smaller drops.
    pub rain_lens_size: f32,
    /// How many times smaller than Tenebris's the drops on the lens are, with
    /// their trails, beads and refraction (`lens-weather`): 1 is Tenebris's
    /// drop space; at 1440x900 its big drop was about 55 px across.
    pub rain_lens_scale: f32,
    /// How strongly the lens mists in cloud (`lens-weather`), 0..1; 0 is off.
    pub lens_mist_strength: f32,
    /// Seconds the lens takes to mist over in cloud, standing still; 0 at once.
    pub lens_mist_fog_s: f32,
    /// Seconds the lens takes to clear after, standing still; 0 at once.
    pub lens_mist_clear_s: f32,
    /// How much faster both run per metre a second of airspeed.
    pub lens_mist_per_mps: f32,
    /// Mist beads per screen height.
    pub lens_mist_beads: f32,
    /// How far the mist blurs, in screen heights.
    pub lens_mist_blur: f32,
    /// How far the mist lifts the image toward its own brightness, 0..1.
    pub lens_mist_whiten: f32,
    /// Terrain impact-ring cells per metre.
    pub rain_ripple_scale: f32,
    pub rain_ripple_strength: f32,
    /// Rivulet lanes across a face (U scale) and down it (V scale).
    pub rain_flow_across: f32,
    pub rain_flow_down: f32,
    pub rain_flow_speed: f32,
    pub rain_flow_strength: f32,
    /// Wet-sheet wave scale, strength and speed on up-faces.
    pub rain_wave_scale: f32,
    pub rain_wave_strength: f32,
    pub rain_wave_speed: f32,
    /// Albedo multiplier when fully wet, 0..1.
    pub rain_wet_darken: f32,
    /// Sun glint exponent and strength.
    pub rain_glint_power: f32,
    pub rain_glint_strength: f32,
    /// Size of the noise cells puddles are cut from, metres.
    pub rain_puddle_scale_m: f32,
    /// Share of a flat, fully soaked face that stands in puddles, 0..1.
    pub rain_puddle_share: f32,
    /// Weight of the sky mirrored in a puddle, 0..1. Wet ground outside a
    /// puddle takes a quarter of it.
    pub rain_mirror_strength: f32,
    /// Strength of the raindrop rings on grass against bare ground, 0..1.
    pub rain_grass_rings: f32,
    /// `lighting-model` wet ground (owner: "kinda dull"): the GGX roughness
    /// of a wet face and of a puddle, 0..1. Only the new model reads them.
    pub rain_wet_roughness: f32,
    pub rain_puddle_roughness: f32,
    /// How bright a lamp's highlight on wet ground is (one: the mockup's).
    pub rain_lamp_specular: f32,
    /// `wet-near-detail` (owner: "simplified 20m from the camera"): how far
    /// from the eye the raindrop rings, the rippled sheet and the rivulets
    /// are drawn, metres, and the band before it they fade out over, metres
    /// (`0 <= fade <= reach`). Past the reach the ground is only wet.
    pub rain_detail_reach_m: f32,
    pub rain_detail_fade_m: f32,
    /// What rain does to a plant (`flora-v2` 13.2; owner, 2026-11-16: "grass
    /// blades shouldnt have rain shader on them"): a detailed tree and every
    /// piece of ground clutter take only this darkening at full wetness, 0..1
    /// (one: none), and none of the wet ground's film.
    pub rain_plant_darken: f32,
    /// The drops on the lens wet and dry over time (`weather-rain` R3; owner,
    /// 2026-11-16): seconds (e-fold) for the lens's wetness to rise toward
    /// the rain reaching it, and to fall when it stops or the eye is under
    /// cover. Both positive.
    pub lens_wet_tau_s: f32,
    pub lens_dry_tau_s: f32,
    /// `weather-rain` 6.4, splashes where rain lands (the approved M32
    /// mockup): slots per near column (S), each firing once a cycle when the
    /// rain says so, and droplets per slot (K). The draw is S x K droplets a
    /// column; S is the first knob to turn down. `1..=64` and `1..=8`.
    pub splash_slots: u32,
    pub splash_droplets: u32,
    /// A slot's cycle, seconds; a splash lives about its first 0.3 s.
    pub splash_period_s: f32,
    /// Droplet sizes, metres: a crown's, a wet-ground splash's, a grass
    /// spray's, and the crown's late jet's.
    pub splash_size_m: [f32; 4],
    /// Launch speed up, m/s, at the low end of each kind's spread, in the
    /// same order.
    pub splash_up_mps: [f32; 4],
    /// Launch speed out, m/s, likewise.
    pub splash_out_mps: [f32; 4],
    /// The share of a slot's cycles that fire in full rain: on a puddle, on
    /// wet bare ground, on grass (grass takes about half, as it takes half
    /// the rings).
    pub splash_keep: [f32; 3],
    /// The droplets' opacity, 0..1.
    pub splash_alpha: f32,

    // ---- Overcast: what the cover over the player does to the light. Names
    // and values are Tenebris's. Each is a fraction taken off (or, for the
    // haze, added on) at full cover, scaled linearly by the cover.
    /// Direct sun on the ground, the water's sun specular and the wet glint.
    pub overcast_sun_dim: f32,
    /// Fill (sky ambient) on the ground.
    pub overcast_amb_dim: f32,
    /// Sky dome Rayleigh scattering: the blue goes grey.
    pub overcast_sky_blue_cut: f32,
    /// Sky dome Mie scattering, as a gain: the white haze comes up.
    pub overcast_sky_haze: f32,
    /// Sky dome sun radiance, which is also the sun disc.
    pub overcast_sky_dim: f32,
    /// Extra distance-haze density per unit cover.
    pub cloud_fog_add: f32,
    /// Distance-haze density multiplier in full rain.
    pub rain_fog_mult: f32,
    /// How much of the sun a full, thick cloud keeps off the ground under it:
    /// the depth of a cloud's shadow, 0..1.
    pub cloud_shadow: f32,

    // ---- The clouds (`shaders/clouds.wgsl`): where they are is the
    // atmosphere's weather map; this is how they are lit. See the
    // cloud-lighting change for the model and what each knob does to it.
    /// How much a metre of full-density cloud absorbs, per metre, in fair
    /// weather: for the view AND for the light, one number for both.
    pub cloud_extinction: f32,
    /// Extinction at full cover, per metre, mixed in by the local cover: a
    /// storm is denser cloud, not only more of it.
    pub cloud_storm_extinction: f32,
    /// Cloud brightness with the sun down.
    pub cloud_night_floor: f32,
    /// The sun's strength on a cloud.
    pub cloud_sun: f32,
    /// Sky light from above, through the cloud over a sample.
    pub cloud_ambient_sky: f32,
    /// Light bounced up off the ground onto a cloud's base.
    pub cloud_ambient_ground: f32,
    /// The phase function's forward lobe (a silver lining toward the sun),
    /// its back lobe, and their blend: Henyey-Greenstein g in -1..1.
    pub cloud_phase_forward: f32,
    pub cloud_phase_back: f32,
    pub cloud_phase_blend: f32,
    /// Multiple scattering (three octaves): each octave's extinction, energy
    /// and phase are these shares of the last, 0..1.
    pub cloud_scatter_extinction_falloff: f32,
    pub cloud_scatter_energy_falloff: f32,
    pub cloud_scatter_phase_falloff: f32,
    /// Detail finer than the atmosphere's cells (`cloud_density`). The floor
    /// under the cover remap, 0..1: at full cover the noise's troughs below
    /// it stay open, so a deck breaks into cells and lanes; tall convective
    /// cloud keeps none and stands solid.
    pub cloud_deck_floor: f32,
    /// How much the fine octaves eat into a cloud's soft edges, 0..1.
    pub cloud_erosion: f32,
    /// How far detail is combed along the wind aloft at `cloud_shear_mps`
    /// and above: 1 for none, and each unit past it one noise cell (about
    /// 230 m) of push, varying from place to place so bands slide past one
    /// another along the flow.
    pub cloud_shear: f32,
    pub cloud_shear_mps: f32,
    /// How far convective cloud (a tall top) takes the cellular texture of
    /// cumulus rather than the smooth one of a deck, 0..1.
    pub cloud_cells: f32,
    // ---- What the clouds cost (`cloud-budget`): the march's resolution and
    // its steps. Quality knobs, not weather.
    /// The resolution the cloud march runs at, as a fraction of the view's
    /// along each axis, 0.25..=1. A full-resolution composite lays it over
    /// the scene.
    pub cloud_render_scale: f32,
    /// The resolution the rain volume's shells are gathered at, as a fraction
    /// of the view's along each axis, 0.25..=1 (`lighting-perf` 2.9). Below
    /// one they are gathered small and laid over the scene at full size,
    /// weighed by depth so an edge takes no rain from past it; one gathers
    /// them at full size, as before.
    pub rain_render_scale: f32,
    /// The march's nearest step, metres. Steps grow with distance from the
    /// eye from here.
    pub cloud_step_m: f32,
    /// The most steps a ray takes through the layer, 8..=256.
    pub cloud_max_steps: u32,
    /// How strongly the air between the eye and a cloud fades it
    /// (`cloud-close-up`), as a multiple of the ground haze's own density
    /// through the same exponential atmosphere: 1 is the ground's haze, 0
    /// turns the fade off. A distant cloud dissolves into what is behind it.
    pub cloud_haze: f32,
    /// Which renderer draws the cloud layer (`cloud-puffs`): `Puffs`, one lit
    /// billboard a puff laid out by the weather, or `March`, the ray march.
    /// `PBD_CLOUD_RENDERER=march|puffs` overrides it for an A/B on one build.
    pub cloud_renderer: CloudRenderer,
    /// How far apart the puffs' sites stand over the sphere, metres.
    pub cloud_puff_spacing_m: f32,
    /// A puff's opacity at full presence, 0..1.
    pub cloud_puff_opacity: f32,
    /// How far the sun wraps round a puff into its shade, 0..1.
    pub cloud_puff_wrap: f32,
    /// How much darker a white puff is at its column's base, 0..1, and a storm
    /// grey one.
    pub cloud_puff_base_shade: f32,
    pub cloud_puff_storm_shade: f32,
    /// The silver lining's strength toward the sun.
    pub cloud_puff_silver: f32,
    /// The optical depth at which a puff is about two thirds opaque: thin
    /// cloud is drawn thin.
    pub cloud_puff_optical_depth: f32,
    /// How far noise eats a puff's edge, 0..1.
    pub cloud_puff_erosion: f32,
    /// A puff fades over this many metres in front of the ground behind it.
    pub cloud_puff_soft_m: f32,
    /// A puff fades in over this distance from the eye, metres; inside it the
    /// near fog carries the cloud.
    pub cloud_puff_near_m: f32,

    // ---- Rain near: Tenebris's shafts of streaks over every raining cell of
    // a lattice fixed to the body, inside the detail range. Beyond it the rain
    // is the volume below.
    /// Size of a rain cell, metres.
    pub rain_cell_m: f32,
    /// Cells nearer than this draw streaks, metres.
    pub rain_detail_range_m: f32,
    /// The band ending at the detail range over which streaks fade out, metres.
    pub rain_lod_blend_m: f32,
    /// Share of a cell's streaks kept at the far edge of the detail range.
    pub rain_lod_far_frac: f32,
    /// Streaks per square metre of a raining cell at the camera.
    pub rain_cell_density: f32,
    /// Width multiplier on a cell streak at the detail range over a near-shower
    /// streak, reached linearly from one at the camera, so a shaft a hundred
    /// metres off is not all sub-pixel and one beside you is not a pole.
    pub rain_cell_width_mult: f32,
    /// Cap on cell streaks per frame.
    pub rain_max_cell_streaks: u32,
    /// Camera altitude above which no rain is drawn and none runs down the
    /// lens, metres. The storm still reads through clouds, overcast and haze.
    pub rain_lod_alt_m: f32,

    // ---- Rain far: a volume marched per pixel between the camera and the
    // ground, the sea or the cloud base, off a map of the field around the
    // camera. See `openspec/changes/storm`.
    /// Cells along a side of the precipitation map (at most 128).
    pub rain_map_size: u32,
    /// Size of a map cell, metres.
    pub rain_map_cell_m: f32,
    /// Extinction per metre of full rain.
    pub rain_volume_density: f32,
    /// How far along a ray the volume is marched, metres.
    pub rain_volume_range_m: f32,
    /// How much longer than wide a falling streak of the volume is.
    pub rain_volume_stretch: f32,
    /// With RAIN SHADOW off (the volume off), the height fog in its place
    /// (`weather-rain` 7): the height over the ground or sea under the eye,
    /// along the body's local up, in which its density falls by e at full
    /// rain, metres. Half as deep at no rain.
    pub rain_height_fog_falloff_m: f32,
    /// The volume's colour, display (sRGB) RGB. Snow is `snow_color`.
    pub rain_volume_color: [f32; 3],
    /// Which renderer draws it (`rain-shells`): `Volume`, the march, or
    /// `Shells`, streaks on cylinders round the eye. `PBD_RAIN_RENDERER=
    /// volume|shells` overrides it for an A/B on one build.
    pub rain_renderer: RainRenderer,
    /// A shell fades over this many metres in front of the ground or the sea.
    pub rain_shell_soft_m: f32,

    // ---- Lightning: where it strikes is the atmosphere's; this is how a
    // strike looks.
    /// How long one strike's flashes last, seconds.
    pub lightning_flash_s: f32,
    /// Brightness a strike lights the cloud from inside with.
    pub lightning_cloud: f32,
    /// Brightness a strike lights the ground and the rain with.
    pub lightning_ground: f32,

    // ---- The overlays (`overlay.rs`, the `overlay` pass in `water.wgsl`):
    // what the map looks like, never what it shows.
    /// How much of the overlay's colour is laid over the scene, 0..1.
    pub overlay_opacity: f32,
    /// One streamline step along the flow, metres. A streak is twelve.
    pub overlay_streak_step_m: f32,
    /// How fast the streaks crawl at the top of the overlay's range: streak
    /// lengths per second. Slower flows crawl slower in proportion.
    pub overlay_streak_scroll: f32,
    /// How bright a streak is laid over the colour, 0..1.
    pub overlay_streak_strength: f32,
}

impl Default for WeatherSettings {
    fn default() -> Self {
        Self {
            wet_fade_tau_s: 1.6,
            snow_switch_s: 3.0,
            gusts: pbd_core::wind::GustSettings::default(),
            rain_fall_mps: 70.0,
            rain_width_m: 0.012,
            rain_streak_m: 1.5,
            rain_color: [0.52, 0.62, 0.90],
            snow_fall_mps: 3.0,
            snow_size_m: 0.07,
            snow_sway_m: 0.5,
            snow_color: [0.93, 0.95, 1.0],
            snow_density: 3.0,
            snow_alpha_near: 0.95,
            snow_alpha_far: 0.6,
            rain_alpha_near: 0.78,
            rain_alpha_far: 0.10,
            shower_radius_m: 18.0,
            shower_column_m: 46.0,
            shower_max_streaks: 1700,
            rain_lens_density: 1.4,
            rain_lens_bend: 0.5,
            rain_lens_rim: 0.2,
            rain_lens_glint: 1.0,
            rain_lens_speed: 1.0,
            rain_lens_size: 0.7,
            rain_lens_scale: 2.0,
            lens_mist_strength: 0.8,
            lens_mist_fog_s: 2.0,
            lens_mist_clear_s: 6.0,
            lens_mist_per_mps: 0.02,
            lens_mist_beads: 220.0,
            lens_mist_blur: 0.008,
            lens_mist_whiten: 0.35,
            rain_ripple_scale: 5.0,
            rain_ripple_strength: 2.0,
            rain_flow_across: 128.0,
            rain_flow_down: 1.0,
            rain_flow_speed: 1.3,
            rain_flow_strength: -2.0,
            rain_wave_scale: 7.0,
            rain_wave_strength: 0.6,
            rain_wave_speed: 1.4,
            rain_wet_darken: 0.72,
            rain_glint_power: 24.0,
            rain_glint_strength: 0.5,
            rain_puddle_scale_m: 0.4,
            rain_puddle_share: 0.35,
            rain_mirror_strength: 1.0,
            rain_grass_rings: 0.5,
            rain_wet_roughness: 0.18,
            rain_puddle_roughness: 0.04,
            rain_lamp_specular: 1.0,
            rain_detail_reach_m: 20.0,
            rain_detail_fade_m: 4.0,
            rain_plant_darken: 0.88,
            lens_wet_tau_s: 3.0,
            lens_dry_tau_s: 2.5,
            splash_slots: 48,
            splash_droplets: 8,
            splash_period_s: 0.5,
            splash_size_m: [0.016, 0.013, 0.011, 0.018],
            splash_up_mps: [1.1, 0.75, 0.5, 1.4],
            splash_out_mps: [0.3, 0.2, 0.15, 0.03],
            splash_keep: [1.0, 0.8, 0.5],
            splash_alpha: 1.0,
            overcast_sun_dim: 0.72,
            overcast_amb_dim: 0.48,
            overcast_sky_blue_cut: 0.75,
            overcast_sky_haze: 0.6,
            overcast_sky_dim: 0.6,
            cloud_fog_add: 0.35,
            rain_fog_mult: 1.6,
            cloud_shadow: 0.8,
            cloud_extinction: 0.0115,
            cloud_storm_extinction: 0.03,
            cloud_night_floor: 0.008,
            cloud_sun: 0.55,
            cloud_ambient_sky: 0.9,
            cloud_ambient_ground: 0.35,
            cloud_phase_forward: 0.8,
            cloud_phase_back: -0.3,
            cloud_phase_blend: 0.5,
            cloud_scatter_extinction_falloff: 0.5,
            cloud_scatter_energy_falloff: 0.5,
            cloud_scatter_phase_falloff: 0.5,
            cloud_deck_floor: 0.45,
            cloud_erosion: 0.5,
            cloud_shear: 2.0,
            cloud_shear_mps: 25.0,
            cloud_cells: 0.6,
            cloud_render_scale: 0.4,
            rain_render_scale: 0.5,
            cloud_step_m: 12.0,
            cloud_max_steps: 48,
            cloud_haze: 3.0,
            cloud_renderer: CloudRenderer::Puffs,
            cloud_puff_spacing_m: 250.0,
            cloud_puff_opacity: 0.95,
            cloud_puff_wrap: 0.6,
            cloud_puff_base_shade: 0.45,
            cloud_puff_storm_shade: 0.75,
            cloud_puff_silver: 1.6,
            cloud_puff_optical_depth: 4.0,
            cloud_puff_erosion: 0.55,
            cloud_puff_soft_m: 60.0,
            cloud_puff_near_m: 120.0,
            rain_cell_m: 60.0,
            rain_detail_range_m: 150.0,
            rain_lod_blend_m: 60.0,
            rain_lod_far_frac: 0.25,
            rain_cell_density: 0.058,
            rain_cell_width_mult: 6.0,
            rain_max_cell_streaks: 9000,
            rain_lod_alt_m: 200.0,
            rain_map_size: 64,
            rain_map_cell_m: 50.0,
            rain_volume_density: 0.003,
            rain_volume_range_m: 2000.0,
            rain_volume_stretch: 10.0,
            rain_height_fog_falloff_m: 250.0,
            rain_renderer: RainRenderer::Volume,
            rain_shell_soft_m: 4.0,
            rain_volume_color: [0.55, 0.58, 0.62],
            lightning_flash_s: 0.7,
            lightning_cloud: 6.0,
            lightning_ground: 0.8,
            overlay_opacity: 0.7,
            overlay_streak_step_m: 50.0,
            overlay_streak_scroll: 0.35,
            overlay_streak_strength: 0.8,
        }
    }
}

impl Validated for WeatherSettings {
    fn validate(&self) -> Result<(), String> {
        let s = self;
        s.gusts.validate()?;
        non_negative(
            "weather scalars",
            &[
                s.wet_fade_tau_s,
                s.rain_fall_mps,
                s.rain_width_m,
                s.rain_streak_m,
                s.shower_radius_m,
                s.shower_column_m,
                s.rain_lens_density,
                s.rain_lens_speed,
                s.rain_lens_size,
                s.lens_mist_fog_s,
                s.lens_mist_clear_s,
                s.lens_mist_per_mps,
                s.lens_mist_beads,
                s.lens_mist_blur,
                s.rain_ripple_scale,
                s.rain_ripple_strength,
                s.rain_flow_across,
                s.rain_flow_down,
                s.rain_flow_speed,
                s.rain_wave_scale,
                s.rain_wave_strength,
                s.rain_wave_speed,
                s.rain_glint_power,
                s.rain_glint_strength,
                s.overcast_sky_haze,
                s.cloud_fog_add,
                s.rain_fog_mult,
                s.cloud_extinction,
                s.cloud_storm_extinction,
                s.rain_map_cell_m,
                s.rain_volume_density,
                s.rain_volume_range_m,
                s.rain_volume_stretch,
                s.lightning_flash_s,
                s.lightning_cloud,
                s.lightning_ground,
                s.rain_detail_range_m,
                s.rain_lod_blend_m,
                s.rain_cell_density,
                s.rain_cell_width_mult,
                s.rain_lod_alt_m,
            ],
        )?;
        finite("rain_flow_strength", &[s.rain_flow_strength])?;
        non_negative("rain_color", &s.rain_color)?;
        non_negative("snow_color", &s.snow_color)?;
        positive("snow fall and size", &[s.snow_fall_mps, s.snow_size_m])?;
        non_negative("snow_sway_m", &[s.snow_sway_m])?;
        (0.0..=10.0)
            .contains(&s.snow_density)
            .then_some(())
            .ok_or("snow_density must be within 0..=10")?;
        non_negative("rain_volume_color", &s.rain_volume_color)?;
        positive("rain_height_fog_falloff_m", &[s.rain_height_fog_falloff_m])?;
        non_negative("rain_lamp_specular", &[s.rain_lamp_specular])?;
        positive("rain_detail_reach_m", &[s.rain_detail_reach_m])?;
        (s.rain_detail_fade_m.is_finite()
            && (0.0..=s.rain_detail_reach_m).contains(&s.rain_detail_fade_m))
        .then_some(())
        .ok_or("rain_detail_fade_m must be within 0..=rain_detail_reach_m")?;
        unit("rain_plant_darken", s.rain_plant_darken)?;
        positive("lens taus", &[s.lens_wet_tau_s, s.lens_dry_tau_s])?;
        (1..=64)
            .contains(&s.splash_slots)
            .then_some(())
            .ok_or("splash_slots must be within 1..=64")?;
        (1..=8)
            .contains(&s.splash_droplets)
            .then_some(())
            .ok_or("splash_droplets must be within 1..=8")?;
        (s.splash_period_s.is_finite() && (0.1..=5.0).contains(&s.splash_period_s))
            .then_some(())
            .ok_or("splash_period_s must be within 0.1..=5")?;
        s.splash_size_m
            .iter()
            .all(|m| m.is_finite() && *m > 0.0 && *m <= 0.2)
            .then_some(())
            .ok_or("splash_size_m must each be within 0 (exclusive) ..= 0.2")?;
        s.splash_up_mps
            .iter()
            .chain(&s.splash_out_mps)
            .all(|v| v.is_finite() && (0.0..=10.0).contains(v))
            .then_some(())
            .ok_or("splash_up_mps and splash_out_mps must each be within 0..=10")?;
        s.splash_keep
            .iter()
            .chain(std::iter::once(&s.splash_alpha))
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            .then_some(())
            .ok_or("splash_keep and splash_alpha must each be within 0..=1")?;
        for (name, value) in [
            ("rain_alpha_near", s.rain_alpha_near),
            ("rain_alpha_far", s.rain_alpha_far),
            ("snow_alpha_near", s.snow_alpha_near),
            ("snow_alpha_far", s.snow_alpha_far),
            ("rain_wet_darken", s.rain_wet_darken),
            ("rain_puddle_share", s.rain_puddle_share),
            ("rain_mirror_strength", s.rain_mirror_strength),
            ("rain_grass_rings", s.rain_grass_rings),
            ("rain_wet_roughness", s.rain_wet_roughness),
            ("rain_puddle_roughness", s.rain_puddle_roughness),
            ("overcast_sun_dim", s.overcast_sun_dim),
            ("overcast_amb_dim", s.overcast_amb_dim),
            ("overcast_sky_blue_cut", s.overcast_sky_blue_cut),
            ("overcast_sky_dim", s.overcast_sky_dim),
            ("cloud_shadow", s.cloud_shadow),
            ("cloud_night_floor", s.cloud_night_floor),
            ("cloud_phase_forward", s.cloud_phase_forward),
            ("cloud_phase_blend", s.cloud_phase_blend),
            (
                "cloud_scatter_extinction_falloff",
                s.cloud_scatter_extinction_falloff,
            ),
            (
                "cloud_scatter_energy_falloff",
                s.cloud_scatter_energy_falloff,
            ),
            ("cloud_scatter_phase_falloff", s.cloud_scatter_phase_falloff),
            ("cloud_deck_floor", s.cloud_deck_floor),
            ("cloud_erosion", s.cloud_erosion),
            ("cloud_cells", s.cloud_cells),
            ("rain_lod_far_frac", s.rain_lod_far_frac),
            ("overlay_opacity", s.overlay_opacity),
            ("overlay_streak_strength", s.overlay_streak_strength),
        ] {
            unit(name, value)?;
        }
        positive(
            "overlay streaks",
            &[s.overlay_streak_step_m, s.overlay_streak_scroll],
        )?;
        (0.25..=1.0)
            .contains(&s.cloud_render_scale)
            .then_some(())
            .ok_or("cloud_render_scale must be within 0.25..=1")?;
        (0.25..=1.0)
            .contains(&s.rain_render_scale)
            .then_some(())
            .ok_or("rain_render_scale must be within 0.25..=1")?;
        positive("cloud_step_m", &[s.cloud_step_m])?;
        (8..=256)
            .contains(&s.cloud_max_steps)
            .then_some(())
            .ok_or("cloud_max_steps must be within 8..=256")?;
        (s.cloud_haze.is_finite() && s.cloud_haze >= 0.0)
            .then_some(())
            .ok_or("cloud_haze must be finite and not negative")?;
        positive(
            "cloud_puff_spacing_m, cloud_puff_soft_m, cloud_puff_near_m, cloud_puff_optical_depth",
            &[
                s.cloud_puff_spacing_m,
                s.cloud_puff_soft_m,
                s.cloud_puff_near_m,
                s.cloud_puff_optical_depth,
            ],
        )?;
        (s.cloud_puff_spacing_m >= 50.0)
            .then_some(())
            .ok_or("cloud_puff_spacing_m must be at least 50")?;
        positive("rain_shell_soft_m", &[s.rain_shell_soft_m])?;
        unit("cloud_puff_opacity", s.cloud_puff_opacity)?;
        unit("cloud_puff_wrap", s.cloud_puff_wrap)?;
        unit("cloud_puff_base_shade", s.cloud_puff_base_shade)?;
        unit("cloud_puff_storm_shade", s.cloud_puff_storm_shade)?;
        unit("cloud_puff_erosion", s.cloud_puff_erosion)?;
        finite("cloud_puff_silver", &[s.cloud_puff_silver])?;
        (s.cloud_puff_silver >= 0.0)
            .then_some(())
            .ok_or("cloud_puff_silver must not be negative")?;
        positive("rain_lens_scale", &[s.rain_lens_scale])?;
        finite("rain_lens_bend", &[s.rain_lens_bend])?;
        (0.0..=2.0)
            .contains(&s.rain_lens_bend)
            .then_some(())
            .ok_or("rain_lens_bend must be within 0..=2: past 2 a drop samples outside itself")?;
        finite("rain_lens_rim", &[s.rain_lens_rim])?;
        unit("rain_lens_rim", s.rain_lens_rim)?;
        non_negative("rain_lens_glint", &[s.rain_lens_glint])?;
        unit("lens_mist_strength", s.lens_mist_strength)?;
        unit("lens_mist_whiten", s.lens_mist_whiten)?;
        (s.cloud_shear >= 1.0)
            .then_some(())
            .ok_or("cloud_shear must be at least 1 (1 draws no shear)")?;
        positive("cloud_shear_mps", &[s.cloud_shear_mps])?;
        (s.rain_puddle_scale_m > 0.0)
            .then_some(())
            .ok_or("rain_puddle_scale_m must be positive")?;
        // A fog multiplier under one would CLEAR the air when it rains.
        (s.rain_fog_mult >= 1.0)
            .then_some(())
            .ok_or("rain_fog_mult must be at least 1")?;
        // Clear must be the higher threshold, or cover would thin the clouds.
        (-1.0..=0.0)
            .contains(&s.cloud_phase_back)
            .then_some(())
            .ok_or("cloud_phase_back must be within -1..0")?;
        non_negative(
            "cloud light",
            &[s.cloud_sun, s.cloud_ambient_sky, s.cloud_ambient_ground],
        )?;
        (s.rain_cell_m >= 1.0)
            .then_some(())
            .ok_or("rain_cell_m must be at least a metre")?;
        (s.rain_map_size >= 2 && s.rain_map_size <= 128)
            .then_some(())
            .ok_or("rain_map_size must be within 2..=128")?;
        (s.lightning_flash_s > 0.0)
            .then_some(())
            .ok_or("lightning_flash_s must be positive")?;
        (s.rain_lod_blend_m <= s.rain_detail_range_m)
            .then_some(())
            .ok_or("rain_lod_blend_m must not exceed rain_detail_range_m")?;
        (s.rain_max_cell_streaks <= 100_000)
            .then_some(())
            .ok_or("rain_max_cell_streaks is capped at 100000")?;
        (s.wet_fade_tau_s > 0.0)
            .then_some(())
            .ok_or("wet_fade_tau_s must be positive")?;
        (s.snow_switch_s > 0.0)
            .then_some(())
            .ok_or("snow_switch_s must be positive")?;
        (s.rain_glint_power >= 1.0)
            .then_some(())
            .ok_or("rain_glint_power must be at least 1")?;
        (s.shower_max_streaks <= 100_000)
            .then_some(())
            .ok_or("shower_max_streaks is capped at 100000")?;
        Ok(())
    }
}

/// Decorative ground clutter: Tenebris's surface scatter, rebuilt as a GPU
/// draw. Names follow its `scatter.yaml` so the two can be read side by side,
/// and the shipped values are its shipped values. What is ours rather than the
/// reference's is the REACH: Tenebris meshes scatter over its whole 300 m
/// planet, and this body is sixteen times that radius, so the clutter needs a
/// range of its own. See `openspec/changes/tenebris-ground-clutter`.
#[derive(Resource, Clone, Debug, PartialEq, Deserialize, ExtractResource)]
#[serde(default, deny_unknown_fields)]
pub struct ScatterSettings {
    /// How far from the camera clutter is drawn at all, metres. Beyond about
    /// 60 m a blade is under two pixels wide and costs a vertex to shimmer;
    /// the approved M13 mockup doubles each plant ring as the default
    /// (`flora-v2` design 9.3), so it is 120 m.
    pub clutter_radius_m: f32,
    /// The last stretch of that reach, metres, over which a piece shrinks into
    /// the ground rather than popping out of existence.
    pub clutter_fade_m: f32,
    /// Probability a grass cell grows a tuft.
    pub grass_chance: f32,
    /// Blades per covered cell, upper bound; a hash picks 60%..100% of it.
    pub grass_blades: f32,
    /// Blade height, metres; a per-blade hash varies it +-20%.
    pub grass_height_m: f32,
    /// Blade half-width at the base, metres.
    pub grass_blade_w_m: f32,
    /// How dark the blade root is against its tip, 0..1, which is what makes a
    /// sward read as lush rather than flat.
    pub grass_base_shade: f32,
    /// Probability a grass cell gets a flower.
    pub flower_chance: f32,
    /// Flower stem height, metres.
    pub flower_height_m: f32,
    /// Probability a bare cell gets a pebble; a grass cell rolls a third of it.
    pub rock_chance: f32,
    /// Pebble footprint radius, metres.
    pub rock_size_m: f32,
    /// Probability a grass or dirt cell gets a leafy bush.
    pub bush_chance: f32,
    /// Bush footprint radius, metres.
    pub bush_size_m: f32,
    /// Probability a desert sand or tundra snow cell grows a dead shrub.
    pub shrub_chance: f32,
    /// Dead-shrub twig length, metres.
    pub shrub_size_m: f32,
    /// The last stretch of the trees' draw range (the finest band, 1200 m),
    /// metres, over which a tree dithers out rather than popping
    /// (`detail-fade`). 0 draws the hard line.
    pub tree_fade_m: f32,
    /// Seconds a landing of new ground detail dissolves from the old blocks to
    /// the new through a screen-door mask, rather than switching in one frame
    /// (`detail-fade`). 0 switches at once.
    pub lod_fade_s: f32,
    /// Seconds a piece of clutter taken by hand takes to sink into the
    /// ground, and to rise again when it grows back (`gather-by-hand`).
    pub taken_sink_s: f32,
    /// The share of each fine band, inward from its edge, across which the two
    /// levels cross-fade with distance through complementary dither masks
    /// (`distance-lod-fade`, Unity's LOD cross-fade width). 0 draws hard edges.
    pub lod_fade_width: f32,
    /// Pixel tufts per covered grass cell, upper bound, when the player's
    /// Pixel grass is on (`flora-v2` design 1); a hash picks 60%..100% of it.
    /// Each takes one of the grass slots, so it shares their budget.
    pub tuft_count: f32,
    /// A tuft's card width and height, metres: the mockup's 0.8 x 0.6.
    pub tuft_width_m: f32,
    pub tuft_height_m: f32,
    /// Probability a grassy cell grows a mushroom, before its biome's weight
    /// (`pbd_core::flora::BIOME_FLORA`).
    pub mushroom_chance: f32,
    /// Probability a grassy cell grows a fern, before its biome's weight.
    pub fern_chance: f32,
    /// Fallen leaves at the height of autumn, 0..1 (`flora-v2` design 9.4):
    /// the share of the ground's leaf slots that have a leaf down.
    pub leaf_fall: f32,
    /// How much thicker the fall lies under a tree than in the open, 0..1.
    pub leaf_under: f32,
    /// A fallen leaf's size against the mockup's two-texel slot, 0.5..2.
    pub leaf_size: f32,
    /// Probability a fruiting biome's tree bears fruit (`flora-v2` design 9.6).
    pub fruit_chance: f32,
    /// The detailed trees' rings (`flora-v2` design 10.4): the near model is
    /// drawn to this distance, metres, cross-fading into the mid cards over
    /// the last 0.3 of it (the mockup's fade width). At most 60 m: the near list's regions
    /// hold the finest cells inside that, twice over.
    pub tree_near_m: f32,
    /// The mid ring's crossed cards to this distance, cross-fading into the
    /// far billboard the same way; past it the billboard to the trees' range.
    pub tree_mid_m: f32,
    /// A tree's cross-fade is a moment in time, never a place (`flora-v2`
    /// 13.3; owner, 2026-11-16: "dithering should either stay or go"): the
    /// seconds a tree takes to fade from one representation to the next once
    /// the camera has carried it across a threshold (zero: a hard switch).
    pub tree_fade_s: f32,
    /// The furthest, metres, the point the trees' representations are
    /// decided at may trail the camera: the fade is shortened to keep under
    /// it when the camera moves fast. Within 1..=6 m, inside the margins the
    /// visibility pass lists the near model and the cards with.
    pub tree_fade_lag_m: f32,
    /// How much of the near model's relief a far tree takes
    /// (`tree-impostor-depth`), 0..=1, unitless: its mid cards and billboard
    /// lit by the normals and root-to-tip AO baked beside their colour, so a
    /// crown has a sunlit side and a shaded one. Zero is the flat card of
    /// `flora-v2` 13.4 (one standing normal and the crown's mean shade).
    pub tree_impostor_relief: f32,
}

impl Default for ScatterSettings {
    fn default() -> Self {
        Self {
            clutter_radius_m: 120.,
            clutter_fade_m: 30.,
            grass_chance: 0.8,
            grass_blades: 18.,
            grass_height_m: 0.55,
            grass_blade_w_m: 0.085,
            grass_base_shade: 0.55,
            flower_chance: 0.12,
            flower_height_m: 0.32,
            rock_chance: 0.10,
            rock_size_m: 0.16,
            bush_chance: 0.05,
            bush_size_m: 0.34,
            shrub_chance: 0.14,
            shrub_size_m: 0.38,
            tree_fade_m: 150.,
            lod_fade_s: 1.0,
            taken_sink_s: 0.25,
            lod_fade_width: 0.3,
            tuft_count: 6.,
            tuft_width_m: 0.8,
            tuft_height_m: 0.6,
            mushroom_chance: 0.05,
            fern_chance: 0.08,
            leaf_fall: 0.45,
            leaf_under: 0.7,
            leaf_size: 1.0,
            fruit_chance: 0.5,
            tree_near_m: 44.,
            tree_mid_m: 90.,
            tree_fade_s: 0.5,
            tree_fade_lag_m: 5.0,
            tree_impostor_relief: 1.0,
        }
    }
}

impl Validated for ScatterSettings {
    fn validate(&self) -> Result<(), String> {
        non_negative(
            "clutter distances",
            &[self.clutter_radius_m, self.clutter_fade_m],
        )?;
        // A reach of zero is the off switch, and an off switch that a config
        // cannot reach is not one: the shader stops at the reach before it ever
        // looks at the fade, so the fade is moot there. Everywhere else a fade
        // longer than the reach would mean every piece is part-faded, which is
        // a config nobody means to write.
        (self.clutter_radius_m == 0. || self.clutter_fade_m <= self.clutter_radius_m)
            .then_some(())
            .ok_or("clutter_fade_m cannot exceed clutter_radius_m")?;
        (self.tree_fade_m.is_finite()
            && (0.0..=crate::planet::band_m()[1]).contains(&self.tree_fade_m))
        .then_some(())
        .ok_or("tree_fade_m must lie within 0 and the trees' 1200 m range")?;
        (self.lod_fade_s.is_finite() && (0.0..=5.0).contains(&self.lod_fade_s))
            .then_some(())
            .ok_or("lod_fade_s must lie within 0 and 5 seconds")?;
        (self.taken_sink_s.is_finite() && (0.05..=5.0).contains(&self.taken_sink_s))
            .then_some(())
            .ok_or("taken_sink_s must lie within 0.05 and 5 seconds")?;
        (self.lod_fade_width.is_finite() && (0.0..=0.5).contains(&self.lod_fade_width))
            .then_some(())
            .ok_or("lod_fade_width must lie within 0 and 0.5 of a band")?;
        unit("grass_chance", self.grass_chance)?;
        unit("flower_chance", self.flower_chance)?;
        unit("rock_chance", self.rock_chance)?;
        unit("bush_chance", self.bush_chance)?;
        unit("shrub_chance", self.shrub_chance)?;
        unit("grass_base_shade", self.grass_base_shade)?;
        unit("mushroom_chance", self.mushroom_chance)?;
        unit("fern_chance", self.fern_chance)?;
        unit("leaf_fall", self.leaf_fall)?;
        unit("leaf_under", self.leaf_under)?;
        unit("fruit_chance", self.fruit_chance)?;
        unit("tree_impostor_relief", self.tree_impostor_relief)?;
        (self.tree_near_m.is_finite() && (10.0..=60.0).contains(&self.tree_near_m))
            .then_some(())
            .ok_or("tree_near_m must lie within 10 and 60 m, the near list's reach")?;
        (self.tree_mid_m.is_finite()
            && self.tree_mid_m >= self.tree_near_m
            && self.tree_mid_m <= crate::planet::band_m()[1])
            .then_some(())
            .ok_or("tree_mid_m must lie between tree_near_m and the trees' range")?;
        (self.tree_fade_s.is_finite() && (0.0..=2.0).contains(&self.tree_fade_s))
            .then_some(())
            .ok_or("tree_fade_s must lie within 0 and 2 s")?;
        (self.tree_fade_lag_m.is_finite() && (1.0..=6.0).contains(&self.tree_fade_lag_m))
            .then_some(())
            .ok_or("tree_fade_lag_m must lie within 1 and 6 m")?;
        (self.leaf_size.is_finite() && (0.5..=2.0).contains(&self.leaf_size))
            .then_some(())
            .ok_or("leaf_size must lie within 0.5 and 2")?;
        non_negative("flora sizes", &[self.tuft_width_m, self.tuft_height_m])?;
        // Each tuft takes a grass slot, so the slots are its budget too.
        (self.tuft_count >= 0. && self.tuft_count <= crate::planet::GRASS_BLADE_BUDGET as f32)
            .then_some(())
            .ok_or("tuft_count must be within 0..=18, the grass slots")?;
        non_negative(
            "clutter sizes",
            &[
                self.grass_height_m,
                self.grass_blade_w_m,
                self.flower_height_m,
                self.rock_size_m,
                self.bush_size_m,
                self.shrub_size_m,
            ],
        )?;
        // The vertex budget covers this many blades and no more; a config that
        // asked for more would silently draw fewer, which is the kind of quiet
        // disagreement between a file and the code this project has a rule
        // about. GRASS_BLADE_BUDGET in planet.rs is the same number.
        (self.grass_blades >= 0. && self.grass_blades <= crate::planet::GRASS_BLADE_BUDGET as f32)
            .then_some(())
            .ok_or("grass_blades must be within 0..=18, the vertex budget")?;
        Ok(())
    }
}

/// The voxel column tier: how far it reaches, how the worms that carve its
/// caves are grown, and the stand-in that keeps a cave interior from being lit
/// like a hillside.
///
/// The worm fields default to `pbd_core::worms::WormField::DEFAULT`, which is
/// where the measured values are recorded, so there is one source for them
/// and this is its override. See `openspec/changes/voxel-columns-and-mining`.
#[derive(Resource, Clone, Debug, PartialEq, Deserialize, ExtractResource)]
#[serde(default, deny_unknown_fields)]
pub struct ColumnSettings {
    /// Great-circle metres from the band anchor out to which columns exist.
    pub reach_m: f32,
    /// Seed lattice cell for the worms, metres of arc. About a base tile.
    pub worm_cell_m: f32,
    /// Mean worms per seed cell.
    pub worm_density: f32,
    /// Shortest and longest worm, metres.
    pub worm_length_m: (f32, f32),
    /// Narrowest and widest tunnel radius, metres.
    pub worm_radius_m: (f32, f32),
    /// Metres a worm advances per step.
    pub worm_step_m: f32,
    /// Most a worm turns in one step, radians.
    pub worm_turn: f32,
    /// Steepest pitch off the tangent plane, radians.
    pub worm_pitch_max: f32,
    /// Share of worms that start at the surface heading down: the openings.
    pub worm_surface_share: f32,
    /// How far under the ground a buried worm starts, metres.
    pub worm_start_depth_m: (f32, f32),
    /// Metres across the noise a worm steers on.
    pub worm_steer_scale_m: f32,
    /// Layers of solid a worm keeps above the bedrock floor.
    pub cave_floor_layers: u32,
    /// Share of cells, 0..1, that grow a glowing flower: one that lights the
    /// ground around it from dusk to dawn wherever its cell is grassy
    /// (`lamps-and-lanterns` decision 8). Here beside the tier that bakes its
    /// light rather than with the clutter that draws it, because the tier is
    /// where the choice is made.
    pub glow_flower_chance: f32,
}

impl Default for ColumnSettings {
    fn default() -> Self {
        let worms = pbd_core::worms::WormField::DEFAULT;
        Self {
            reach_m: 90.,
            worm_cell_m: worms.cell_m,
            worm_density: worms.density,
            worm_length_m: worms.length_m,
            worm_radius_m: worms.radius_m,
            worm_step_m: worms.step_m,
            worm_turn: worms.turn,
            worm_pitch_max: worms.pitch_max,
            worm_surface_share: worms.surface_share,
            worm_start_depth_m: worms.start_depth_m,
            worm_steer_scale_m: worms.steer_scale_m,
            cave_floor_layers: worms.floor_layers as u32,
            glow_flower_chance: 0.01,
        }
    }
}

impl ColumnSettings {
    /// The worms these settings grow.
    pub fn worms(&self) -> pbd_core::worms::WormField {
        pbd_core::worms::WormField {
            cell_m: self.worm_cell_m,
            density: self.worm_density,
            length_m: self.worm_length_m,
            radius_m: self.worm_radius_m,
            step_m: self.worm_step_m,
            turn: self.worm_turn,
            pitch_max: self.worm_pitch_max,
            surface_share: self.worm_surface_share,
            start_depth_m: self.worm_start_depth_m,
            steer_scale_m: self.worm_steer_scale_m,
            floor_layers: self.cave_floor_layers as usize,
        }
    }
}

fn ordered(name: &str, range: (f32, f32)) -> Result<(), String> {
    positive(name, &[range.0, range.1])?;
    (range.0 <= range.1)
        .then_some(())
        .ok_or_else(|| format!("{name} must be (min, max) with min <= max"))
}

impl Validated for ColumnSettings {
    fn validate(&self) -> Result<(), String> {
        // A reach of zero is the off switch: no columns, and every cell answers
        // from the heightfield exactly as it did before this tier existed.
        non_negative("reach_m", &[self.reach_m])?;
        positive("worm_cell_m", &[self.worm_cell_m])?;
        non_negative("worm_density", &[self.worm_density])?;
        ordered("worm_length_m", self.worm_length_m)?;
        ordered("worm_radius_m", self.worm_radius_m)?;
        ordered("worm_start_depth_m", self.worm_start_depth_m)?;
        positive("worm_step_m", &[self.worm_step_m, self.worm_steer_scale_m])?;
        non_negative("worm_turn", &[self.worm_turn, self.worm_pitch_max])?;
        unit("worm_surface_share", self.worm_surface_share)?;
        unit("glow_flower_chance", self.glow_flower_chance)?;
        ((self.cave_floor_layers as usize) < pbd_core::column::LAYERS)
            .then_some(())
            .ok_or("cave_floor_layers must be inside the column span")?;
        Ok(())
    }
}

/// Loads every config file once at startup. Inserted before any plugin that
/// reads them, so a system can take `Res<WaterSettings>` unconditionally.
/// The simulated atmosphere's knobs (`pbd_core::atmosphere`), from
/// `atmosphere.ron`. The defaults are the core's; this only carries them into
/// the app as a resource.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct AtmosphereConfig(pub pbd_core::atmosphere::AtmosphereSettings);

impl Validated for pbd_core::atmosphere::AtmosphereSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::atmosphere::AtmosphereSettings::validate(self)
    }
}

/// The three craft (`pbd_core::vehicle::spec`), from `vehicles.ron`.
impl Validated for pbd_core::vehicle::spec::VehicleSpecs {
    fn validate(&self) -> Result<(), String> {
        pbd_core::vehicle::spec::VehicleSpecs::validate(self)
    }
}

/// Every number the craft are made of, loaded once.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct VehiclesConfig(pub pbd_core::vehicle::spec::VehicleSpecs);

/// What lives in the water (`pbd_core::fauna`), from `fauna.ron`.
impl Validated for pbd_core::fauna::FaunaSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::fauna::FaunaSettings::validate(self)
    }
}

/// Every body's species, how they school and how the rod works, loaded once.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct FaunaConfig(pub pbd_core::fauna::FaunaSettings);

/// Keeping animals (`pbd_core::husbandry`), from `husbandry.ron`.
impl Validated for pbd_core::husbandry::HusbandrySettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::husbandry::HusbandrySettings::validate(self)
    }
}

/// How the beavers and otters move (`crate::critters`), from
/// `creature_motion.ron`.
impl Validated for crate::critters::motion::CreatureMotion {
    fn validate(&self) -> Result<(), String> {
        crate::critters::motion::CreatureMotion::validate(self)
    }
}

/// Every land species and how each is kept, loaded once.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct HusbandryConfig(pub pbd_core::husbandry::HusbandrySettings);

/// How long each material takes to break with each tool (`pbd_core::dig`).
impl Validated for pbd_core::dig::DigSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::dig::DigSettings::validate(self)
    }
}

/// The break times, loaded once.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct DigConfig(pub pbd_core::dig::DigSettings);

impl Validated for pbd_core::farming::FarmSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::farming::FarmSettings::validate(self)
    }
}

/// The crops' days and yields (`farming.ron`), loaded once.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct FarmConfig(pub pbd_core::farming::FarmSettings);

/// `farming.ron` read again, for what needs the wild plants outside the ECS
/// (the building planner's whole-site check): the one file, the same rule.
pub fn farm_settings() -> pbd_core::farming::FarmSettings {
    load("farming")
}

impl Validated for pbd_core::power::PowerSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::power::PowerSettings::validate(self)
    }
}

/// `power.ron` (`early-power` design 9), read and checked.
pub fn power_settings() -> pbd_core::power::PowerSettings {
    load("power")
}

impl Validated for pbd_core::automation::AutomationSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::automation::AutomationSettings::validate(self)
    }
}

/// `automation.ron` (`early-automation` design 11), read and checked.
pub fn automation_settings() -> pbd_core::automation::AutomationSettings {
    load("automation")
}

impl Validated for pbd_core::station::RecipeFile {
    fn validate(&self) -> Result<(), String> {
        pbd_core::station::RecipeFile::validate(self)
    }
}

impl Validated for pbd_core::gather::GatherSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::gather::GatherSettings::validate(self)
    }
}

/// Tier 0 off the ground (`gather.ron`, `tool-crafting`), loaded once.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct GatherConfig(pub pbd_core::gather::GatherSettings);

impl Validated for pbd_core::saplings::SaplingSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::saplings::SaplingSettings::validate(self)
    }
}

/// Saplings (`saplings.ron`, `tree-saplings`), loaded once.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct SaplingConfig(pub pbd_core::saplings::SaplingSettings);

impl Validated for pbd_core::regrow::RegrowSettings {
    fn validate(&self) -> Result<(), String> {
        pbd_core::regrow::RegrowSettings::validate(self)
    }
}

/// Regrowing wild plants (`regrow.ron`, `regrow-everything`), loaded once.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct RegrowConfig(pub pbd_core::regrow::RegrowSettings);

/// Every station's recipes (`recipes.ron`, then the kitchen's from
/// `cooking.ron`), resolved once: one book, so every station follows one
/// set of rules (`cooking` design S4).
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct Recipes(pub pbd_core::station::RecipeBook);

impl Validated for pbd_core::cooking::CookingFile {
    fn validate(&self) -> Result<(), String> {
        pbd_core::cooking::CookingFile::validate(self)
    }
}

/// The kitchen (`cooking.ron`), resolved once: dishes, effects, and the
/// recipes waiting on another branch's goods.
#[derive(Resource, Clone, Debug, PartialEq, Default)]
pub struct KitchenConfig(pub pbd_core::cooking::Kitchen);

/// The station recipes and the kitchen's in one book, and the kitchen.
pub fn recipe_book() -> (Recipes, KitchenConfig) {
    let mut book = load::<pbd_core::station::RecipeFile>("recipes")
        .resolve()
        .expect("validated on load");
    let kitchen = load::<pbd_core::cooking::CookingFile>("cooking")
        .resolve()
        .expect("validated on load");
    for (code, missing) in &kitchen.pending {
        info!("recipe {code} is pending: no {missing:?} in this build");
    }
    for recipe in &kitchen.recipes {
        assert!(
            book.get(&recipe.code).is_none(),
            "recipe {} is in recipes.ron and cooking.ron",
            recipe.code
        );
    }
    book.recipes.extend(kitchen.recipes.iter().cloned());
    (Recipes(book), KitchenConfig(kitchen))
}

/// Where the tool in hand sits and how it moves (`held.rs`).
#[cfg(feature = "desktop")]
impl Validated for crate::held::HeldSettings {
    fn validate(&self) -> Result<(), String> {
        crate::held::HeldSettings::validate(self)
    }
}

/// The dust and leaves of a hit or felled tree (`tree_fx.rs`).
#[cfg(feature = "desktop")]
impl Validated for crate::tree_fx::TreeFxSettings {
    fn validate(&self) -> Result<(), String> {
        crate::tree_fx::TreeFxSettings::validate(self)
    }
}

/// The held tools' placement, loaded once.
#[cfg(feature = "desktop")]
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct HeldConfig(pub crate::held::HeldSettings);

/// The lighting model (`lighting-model`): which one draws, and its knobs.
#[derive(Resource, Clone, Debug, PartialEq, Deserialize, ExtractResource)]
#[serde(default, deny_unknown_fields)]
pub struct LightingSettings {
    /// The new model (true, the owner's pick) or today's (false). The
    /// environment variable `PBD_LIGHTING=today` forces today's, so
    /// `perf_suite` can run both from one build, interleaved.
    pub new_model: bool,
    /// L6 metering: the scene's mean luminance that maps to mid grey, and
    /// how far toward it the eye goes (0..1, the mockup's 0.62).
    pub exposure_key: f32,
    pub exposure_gain: f32,
    /// The eye's range, EV either side of none. At night the top comes down
    /// by `night_ev_cut`, so a lamp-lit wall stays under the curve's shoulder
    /// and keeps its warmth (owner).
    pub exposure_min_ev: f32,
    pub exposure_max_ev: f32,
    pub night_ev_cut: f32,
    /// How fast the eye follows, EV per second.
    pub adapt_ev_per_s: f32,
    /// Bloom (owner: visible): Bevy's bloom, its intensity and the HDR level
    /// it starts at.
    pub bloom_intensity: f32,
    /// Whether bloom is on before the player says (Settings, GRAPHICS). Left
    /// out, it is off on a Mac and on elsewhere (owner, 2026-10-28: Bevy's
    /// bloom costs 2.4 ms on an M4 Max, "turn it off on mac and have a config
    /// in options to turn it on in pc"). The player's choice is kept in
    /// `saves/preferences.ron`.
    pub bloom: Option<bool>,
    pub bloom_threshold: f32,
    /// Which bloom: our own lighter one (`bloom.rs`, task 3.3) or Bevy's.
    pub bloom_lite: bool,
    /// The grade: the white balance's shift at golden hour and at night
    /// (added to one, per channel), the saturation, and how much of it night
    /// and a full deck take away. Night is cooled by the moon's own colour,
    /// not by the grade (owner).
    pub golden_balance: [f32; 3],
    pub night_balance: [f32; 3],
    pub saturation: f32,
    pub night_desaturate: f32,
    pub cover_desaturate: f32,
    /// Dither amplitude in eight-bit steps (zero turns it off).
    pub dither: f32,
    /// A lantern's panes and a flame, as HDR: bright enough to bloom (the
    /// mockup's 6).
    pub lamp_glow: f32,
    /// The night sky's fill on what it lights (the moon's and the stars'
    /// light in the sky's SH, `pbd_core::sky_light::sky_radiance`) against
    /// the mockup's, a gain by the night's share, so day and dusk are as
    /// they were (`intro-cutscene` design 34, the owner: "Bump ambient light
    /// up at night time as well"). Terrain, props and craft alike; the sky
    /// drawn is not changed.
    pub night_sky_fill: f32,
    /// The intro cutscene's own night fill over home, a gain on top of
    /// `night_sky_fill` by the night's share (`intro-cutscene` design 36,
    /// the owner: "bump the ambient night light up?"). Eased in from the cut
    /// into the cabin while the camera is over home, out at a far world and
    /// when it ends; one is none. Play never takes it.
    pub intro_night_fill: f32,
    /// `moonlight` design 2: what a full Lantern at its orbit's distance
    /// gives a face turned to it, in the shaders' units (the noon sun about
    /// one); the other moons and the phases are measured against it. Zero:
    /// no moonlight.
    pub moon_light: f32,
    /// The moonlight's colour (linear rgb, a cool silver-blue), before the
    /// air between reddens it near the horizon.
    pub moon_tint: [f32; 3],
    /// L3: contact-hardening sun shadows in the two finest cascades (PCSS
    /// lite). Off keeps today's 3 x 3 filter. `PBD_SOFT_SHADOWS=0` forces
    /// it off for A/B runs.
    pub soft_shadows: bool,
    /// The sun's apparent size against the real one (owner: x12), which sets
    /// how fast a shadow softens away from its caster.
    pub sun_size: f32,
    /// How much wider the sun looks under a full deck (the mockup's 5): an
    /// overcast day softens its shadows instead of only dimming them.
    pub shadow_cover_soften: f32,
    /// L8: a wet face's reflected ray walks the block grid near the camera
    /// (voxels first, owner), this far. Off mirrors only the sky.
    /// `PBD_REFLECT=0` forces it off for A/B runs.
    pub reflections: bool,
    pub reflection_reach_m: f32,
    /// L8's traces (the walk and wet ground's screen trace) at this scale of
    /// the view, 0.25..=1 (`lighting-perf` 2.8): under one, the terrain asks
    /// and a pass of that size traces one pixel in each block, laid back over
    /// by depth and ray; at one, the terrain traces every wet pixel inline,
    /// as before. A view without MSAA always traces inline.
    pub reflect_render_scale: f32,
    /// L4: the sun's bounce in the voxel field, and how strong it is drawn.
    /// `PBD_BOUNCE=0` forces it off for A/B runs.
    pub bounce: bool,
    pub bounce_strength: f32,
    /// L7: lamps lit by the bake (direction, shadow and a bounce) instead of
    /// the flood fill. `PBD_LAMP_BAKE=0` forces it off for A/B runs.
    pub lamp_bake: bool,
}

impl Default for LightingSettings {
    fn default() -> Self {
        Self {
            new_model: true,
            exposure_key: 0.16,
            exposure_gain: 0.62,
            exposure_min_ev: -1.0,
            exposure_max_ev: 2.0,
            night_ev_cut: 0.6,
            adapt_ev_per_s: 2.0,
            bloom_intensity: 0.2,
            bloom: None,
            bloom_threshold: 1.0,
            bloom_lite: true,
            golden_balance: [0.07, 0.005, -0.10],
            night_balance: [0.03, 0.0, -0.04],
            saturation: 1.08,
            night_desaturate: 0.05,
            cover_desaturate: 0.15,
            dither: 1.0,
            lamp_glow: 6.0,
            night_sky_fill: 1.0,
            intro_night_fill: 1.0,
            moon_light: 0.12,
            moon_tint: [0.60, 0.76, 1.0],
            soft_shadows: true,
            sun_size: 12.0,
            shadow_cover_soften: 2.0,
            reflections: true,
            reflection_reach_m: 48.0,
            reflect_render_scale: 0.5,
            bounce: true,
            bounce_strength: 1.0,
            lamp_bake: true,
        }
    }
}

impl Validated for LightingSettings {
    fn validate(&self) -> Result<(), String> {
        positive("exposure_key", &[self.exposure_key])?;
        unit("exposure_gain", self.exposure_gain)?;
        finite(
            "exposure_min_ev",
            &[self.exposure_min_ev, self.exposure_max_ev],
        )?;
        (self.exposure_min_ev <= self.exposure_max_ev)
            .then_some(())
            .ok_or("exposure_min_ev must not exceed exposure_max_ev")?;
        non_negative(
            "lighting",
            &[
                self.night_ev_cut,
                self.adapt_ev_per_s,
                self.bloom_intensity,
                self.bloom_threshold,
                self.saturation,
                self.night_desaturate,
                self.cover_desaturate,
                self.dither,
                self.lamp_glow,
                self.night_sky_fill,
                self.intro_night_fill,
                self.moon_light,
                self.sun_size,
                self.shadow_cover_soften,
                self.reflection_reach_m,
                self.bounce_strength,
            ],
        )?;
        (0.25..=1.0)
            .contains(&self.reflect_render_scale)
            .then_some(())
            .ok_or("reflect_render_scale must be within 0.25..=1")?;
        non_negative("moon_tint", &self.moon_tint)?;
        finite("golden_balance", &self.golden_balance)?;
        finite("night_balance", &self.night_balance)
    }
}

impl LightingSettings {
    /// Bloom before the player has chosen: the config's say, else off on a
    /// Mac and on elsewhere.
    pub fn bloom_by_default(&self) -> bool {
        self.bloom.unwrap_or(!cfg!(target_os = "macos"))
    }

    /// L3: the tangent of the sun's apparent radius in a clear sky, the
    /// penumbra's metres per metre from caster to receiver; zero while
    /// contact-hardening shadows are off (or today's model draws).
    pub fn shadow_spread(&self) -> f32 {
        if !self.new_model_on() || !self.soft_shadows || ENV.soft_shadows_off {
            return 0.0;
        }
        (pbd_core::sky_light::SUN_RADIUS_RAD * self.sun_size).tan()
    }

    /// L7: whether the lamps are baked and drawn from the bake.
    pub fn lamp_bake_on(&self) -> bool {
        self.new_model_on() && self.lamp_bake && !ENV.lamp_bake_off
    }

    /// L4: whether the sun's bounce is baked and drawn.
    pub fn bounce_on(&self) -> bool {
        self.new_model_on() && self.bounce && !ENV.bounce_off
    }

    /// L8: whether any part of the reflections runs, after the
    /// environment's say (`PBD_REFLECT`, [`ReflectOff`]).
    pub fn reflections_on(&self) -> bool {
        self.reflect_base() && !REFLECT_OFF.all()
    }

    /// L8: whether a wet face's reflected ray walks the columns at the
    /// player's `level`: the voxel walk, which LOW and OFF leave out
    /// (`reflection-quality`: the owner's "raycast thing where it finds the
    /// geometry facing groundward").
    pub fn reflect_walk_on(&self, level: Reflections) -> bool {
        self.reflect_base() && !REFLECT_OFF.walk && level >= Reflections::Medium
    }

    /// L8: whether a wet face's ray that the walk did not stop marches the
    /// screen (last frame's capture). OFF leaves it out.
    pub fn reflect_screen_on(&self, level: Reflections) -> bool {
        self.reflect_base() && !REFLECT_OFF.screen && level >= Reflections::Low
    }

    /// L8: whether the sea's reflected ray marches the screen. OFF leaves it
    /// out.
    pub fn reflect_sea_on(&self, level: Reflections) -> bool {
        self.reflect_base() && !REFLECT_OFF.sea && level >= Reflections::Low
    }

    /// L8: whether last frame's colour and distances are captured for the
    /// screen traces to read. Off, both screen traces see no history and
    /// return nothing, as they do on the first frame. OFF captures nothing.
    pub fn reflect_capture_on(&self, level: Reflections) -> bool {
        self.reflect_base() && !REFLECT_OFF.capture && level >= Reflections::Low
    }

    /// L8 (`lighting-perf` 2.8): whether the terrain leaves its traces to the
    /// half-size pass. Both traces off, there is nothing to trace.
    pub fn reflect_split_on(&self, level: Reflections) -> bool {
        self.reflect_scale() < 1.0 && (self.reflect_walk_on(level) || self.reflect_screen_on(level))
    }

    /// Whether some level splits, so its pipeline is compiled behind the
    /// loading screen whatever level the game starts at (`reflection-quality`
    /// 4).
    pub fn reflect_split_possible(&self) -> bool {
        self.reflect_split_on(Reflections::High)
    }

    /// How far wet ground's walk and screen trace reach, m: MEDIUM halves
    /// `reflection_reach_m` (`reflection-quality` 2).
    pub fn reflect_reach_m(&self, level: Reflections) -> f32 {
        match level {
            Reflections::Medium => self.reflection_reach_m * 0.5,
            _ => self.reflection_reach_m,
        }
    }

    /// L8's trace scale, after the environment's say (`PBD_REFLECT_SCALE`).
    pub fn reflect_scale(&self) -> f32 {
        ENV.reflect_scale.unwrap_or(self.reflect_render_scale)
    }

    /// L8 as the model and the config have it, before `PBD_REFLECT`.
    fn reflect_base(&self) -> bool {
        self.new_model_on() && self.reflections
    }

    /// Whether the new model draws, after the environment's say.
    pub fn new_model_on(&self) -> bool {
        ENV.lighting.unwrap_or(self.new_model)
    }
}

/// The player's REFLECTIONS (`reflection-quality`), laid over the switches
/// above: HIGH is L8 as it was; MEDIUM halves wet ground's reach; LOW drops
/// the voxel walk and keeps the screen traces; OFF runs no reflection pass.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Deserialize,
)]
pub enum Reflections {
    Off,
    Low,
    Medium,
    #[default]
    High,
}

impl Reflections {
    /// Low to high: the slider's steps.
    pub const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> pbd_core::locale::Localized {
        pbd_core::locale::tr(match self {
            Self::Off => "menu.quality.off",
            Self::Low => "menu.quality.low",
            Self::Medium => "menu.quality.medium",
            Self::High => "menu.quality.high",
        })
    }

    /// From a flag's word.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "off" => Some(Self::Off),
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }
}

/// The player's SHADOW QUALITY (`shadow-quality`; owner, 2026-11-17: "reduce
/// to 2? 1024 in size, and is there some way to blur them? also add shadow
/// quality slider"). ULTRA is the sun's shadows as they were before the
/// setting: four cascades of 2048.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, Deserialize,
)]
pub enum ShadowQuality {
    #[default]
    Low,
    Medium,
    High,
    Ultra,
}

impl ShadowQuality {
    /// Low to high: the slider's steps.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    pub fn label(self) -> pbd_core::locale::Localized {
        pbd_core::locale::tr(match self {
            Self::Low => "menu.quality.low",
            Self::Medium => "menu.quality.medium",
            Self::High => "menu.quality.high",
            Self::Ultra => "menu.quality.ultra",
        })
    }

    /// From a flag's word.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "ultra" => Some(Self::Ultra),
            _ => None,
        }
    }

    /// How many cascades are drawn, finest first.
    pub fn cascades(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 3,
            Self::High | Self::Ultra => 4,
        }
    }

    /// Texels along a side of each cascade's map.
    pub fn texels(self) -> u32 {
        match self {
            Self::Ultra => 2048,
            _ => 1024,
        }
    }

    /// How far the sun's shadows reach, metres, on foot and in flight
    /// (owner, 2026-11-17: "max distance should be 200m?"). ULTRA's is the
    /// reach as it was: 900 m on foot, growing with the horizon in flight.
    pub fn reach_m(self) -> f64 {
        match self {
            Self::Ultra => f64::INFINITY,
            _ => 200.0,
        }
    }

    /// The blur: the soft filter's least radius and the 3 x 3 filter's
    /// spacing, in texels. ULTRA's are the filters as they were.
    pub fn blur_texels(self) -> (f32, f32) {
        match self {
            Self::Low => (1.5, 1.35),
            Self::Medium => (1.0, 1.15),
            Self::High => (0.75, 1.0),
            Self::Ultra => (0.5, 1.0),
        }
    }
}

/// The shadow quality the render world draws at; the player's setting
/// follows into it (`settings::follow_shadows`).
/// ULTRA where nothing has chosen, the shadows as they were.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, ExtractResource)]
pub struct SunShadowQuality(pub ShadowQuality);

impl Default for SunShadowQuality {
    fn default() -> Self {
        Self(ShadowQuality::Ultra)
    }
}

/// The level the render world draws at; the player's setting follows into it
/// (`settings::follow_reflections`). HIGH where nothing has chosen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, ExtractResource)]
pub struct ReflectQuality(pub Reflections);

/// `PBD_REFLECT`: a pricing instrument (`lighting-perf` 1.1), not a
/// setting. `0` switches every part of L8 off, as it always has; otherwise a
/// comma list of the parts to switch off: `walk` (wet ground's voxel walk),
/// `screen` (wet ground's screen trace), `terrain` (both of those), `sea`
/// (the sea's screen trace) and `capture` (last frame's capture, which both
/// screen traces read). Read once: the environment does not change in a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReflectOff {
    pub walk: bool,
    pub screen: bool,
    pub sea: bool,
    pub capture: bool,
}

impl ReflectOff {
    /// The parts `value` switches off; an unknown word is reported and
    /// switches nothing off.
    pub fn parse(value: Option<&str>) -> Self {
        let mut off = Self::default();
        let Some(value) = value else {
            return off;
        };
        for word in value.split(',').map(str::trim).filter(|w| !w.is_empty()) {
            match word {
                "0" => {
                    off = Self {
                        walk: true,
                        screen: true,
                        sea: true,
                        capture: true,
                    }
                }
                "walk" => off.walk = true,
                "screen" => off.screen = true,
                "terrain" => {
                    off.walk = true;
                    off.screen = true;
                }
                "sea" => off.sea = true,
                "capture" => off.capture = true,
                other => warn!(
                    "PBD_REFLECT: `{other}` is not a part (walk, screen, terrain, sea, capture or 0)"
                ),
            }
        }
        off
    }

    /// Every part off: `PBD_REFLECT=0` or all four named.
    pub fn all(&self) -> bool {
        self.walk && self.screen && self.sea && self.capture
    }
}

/// The lighting model's A/B switches (`PBD_LIGHTING`, `PBD_SOFT_SHADOWS`,
/// `PBD_LAMP_BAKE`, `PBD_BOUNCE`), read once (`lighting-perf` 2.5): they were
/// read on every call, several times a frame, and the environment does not
/// change in a run.
struct LightingEnv {
    lighting: Option<bool>,
    soft_shadows_off: bool,
    lamp_bake_off: bool,
    bounce_off: bool,
    /// `PBD_REFLECT_SCALE=<0.25..=1>` overrides `reflect_render_scale`, so
    /// one exe runs both sizes interleaved (`lighting-perf` 2.8).
    reflect_scale: Option<f32>,
}

static ENV: std::sync::LazyLock<LightingEnv> = std::sync::LazyLock::new(|| {
    let zero = |name: &str| std::env::var(name).is_ok_and(|v| v == "0");
    LightingEnv {
        lighting: match std::env::var("PBD_LIGHTING").ok().as_deref() {
            Some("today") => Some(false),
            Some("new") => Some(true),
            _ => None,
        },
        soft_shadows_off: zero("PBD_SOFT_SHADOWS"),
        lamp_bake_off: zero("PBD_LAMP_BAKE"),
        bounce_off: zero("PBD_BOUNCE"),
        reflect_scale: std::env::var("PBD_REFLECT_SCALE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| (0.25..=1.0).contains(v)),
    }
});

static REFLECT_OFF: std::sync::LazyLock<ReflectOff> =
    std::sync::LazyLock::new(|| ReflectOff::parse(std::env::var("PBD_REFLECT").ok().as_deref()));

pub struct ConfigPlugin;

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        let (recipes, kitchen) = recipe_book();
        app.insert_resource(load::<WaterSettings>("water"))
            .insert_resource(load::<WeatherSettings>("weather"))
            .insert_resource(load::<ScatterSettings>("scatter"))
            .insert_resource(load::<ColumnSettings>("column"))
            .insert_resource({
                let lighting = load::<LightingSettings>("lighting");
                crate::planet::set_night_sky_fill(lighting.night_sky_fill);
                lighting
            })
            .insert_resource(AtmosphereConfig(load("atmosphere")))
            .insert_resource(VehiclesConfig(load("vehicles")))
            .insert_resource(FaunaConfig(load("fauna")))
            .insert_resource(HusbandryConfig(load("husbandry")))
            .insert_resource(crate::critters::CreatureMotionConfig(load(
                "creature_motion",
            )))
            .insert_resource(DigConfig(load("dig")))
            .insert_resource(FarmConfig(load("farming")))
            .insert_resource(GatherConfig(load("gather")))
            .insert_resource(SaplingConfig(load("saplings")))
            .insert_resource(RegrowConfig(load("regrow")))
            .insert_resource(recipes)
            .insert_resource(kitchen);
        #[cfg(feature = "desktop")]
        app.insert_resource(HeldConfig(load("held")));
        #[cfg(feature = "desktop")]
        app.insert_resource(load::<crate::tree_fx::TreeFxSettings>("tree_fx"));
        app.add_plugins((
            bevy::render::extract_resource::ExtractResourcePlugin::<WaterSettings>::default(),
            bevy::render::extract_resource::ExtractResourcePlugin::<WeatherSettings>::default(),
            bevy::render::extract_resource::ExtractResourcePlugin::<ScatterSettings>::default(),
            bevy::render::extract_resource::ExtractResourcePlugin::<ColumnSettings>::default(),
            bevy::render::extract_resource::ExtractResourcePlugin::<LightingSettings>::default(),
            bevy::render::extract_resource::ExtractResourcePlugin::<ReflectQuality>::default(),
        ));
        app.init_resource::<ReflectQuality>();
    }
}

#[cfg(test)]
mod tests {
    /// `PBD_REFLECT` prices L8's parts apart (`lighting-perf` 1.1): `0`
    /// keeps switching all of them off, and a comma list switches off only
    /// the parts it names, so `sea` leaves wet ground tracing.
    #[test]
    fn reflect_off_names_the_parts() {
        use super::ReflectOff;
        assert_eq!(ReflectOff::parse(None), ReflectOff::default());
        assert!(ReflectOff::parse(Some("0")).all());
        let sea = ReflectOff::parse(Some("sea"));
        assert!(sea.sea && !sea.walk && !sea.screen && !sea.capture);
        let terrain = ReflectOff::parse(Some("terrain, capture"));
        assert!(terrain.walk && terrain.screen && terrain.capture && !terrain.sea);
        assert!(ReflectOff::parse(Some("walk,screen,sea,capture")).all());
        assert_eq!(ReflectOff::parse(Some("1")), ReflectOff::default());
    }

    /// `reflection-quality`: what each REFLECTIONS level runs. HIGH is L8 as
    /// it was; MEDIUM halves the reach; LOW drops the voxel walk and keeps
    /// the screen traces; OFF runs nothing, so nothing splits.
    #[test]
    fn each_reflections_level_runs_its_parts() {
        use super::{LightingSettings, Reflections};
        let l = LightingSettings::default();
        let parts = |level| {
            (
                l.reflect_capture_on(level),
                l.reflect_walk_on(level),
                l.reflect_screen_on(level),
                l.reflect_sea_on(level),
                l.reflect_split_on(level),
            )
        };
        assert_eq!(parts(Reflections::High), (true, true, true, true, true));
        assert_eq!(parts(Reflections::Medium), (true, true, true, true, true));
        assert_eq!(parts(Reflections::Low), (true, false, true, true, true));
        assert_eq!(parts(Reflections::Off), (false, false, false, false, false));
        assert_eq!(l.reflect_reach_m(Reflections::High), l.reflection_reach_m);
        assert_eq!(
            l.reflect_reach_m(Reflections::Medium),
            l.reflection_reach_m * 0.5
        );
        assert!(l.reflect_split_possible());
        assert_eq!(Reflections::default(), Reflections::High);
        for level in Reflections::ALL {
            assert_eq!(
                Reflections::parse(&level.label().to_lowercase()),
                Some(level)
            );
        }
    }

    use super::*;

    const WATER_RON: &str = include_str!("../../../assets/config/water.ron");
    const WEATHER_RON: &str = include_str!("../../../assets/config/weather.ron");
    const ATMOSPHERE_RON: &str = include_str!("../../../assets/config/atmosphere.ron");
    const VEHICLES_RON: &str = include_str!("../../../assets/config/vehicles.ron");
    const FAUNA_RON: &str = include_str!("../../../assets/config/fauna.ron");
    const DIG_RON: &str = include_str!("../../../assets/config/dig.ron");
    #[cfg(feature = "desktop")]
    const HELD_RON: &str = include_str!("../../../assets/config/held.ron");

    /// `no-tides` design 4: a `water.ron` from before the tide was removed
    /// still names `tide_range_m`; it loads, and the key is ignored.
    #[test]
    fn an_old_water_ron_with_a_tide_still_loads() {
        let old = WATER_RON.replacen("detail_fade:", "tide_range_m: 3.0,\n    detail_fade:", 1);
        assert!(old.contains("tide_range_m"));
        let water: WaterSettings = ron::from_str(&old).unwrap();
        water.validate().unwrap();
        assert_eq!(water, WaterSettings::default());
    }

    /// `rivers-reach-the-sea` design 10.3: the white water on fast tops is
    /// shipped on, and a weight past one or a full speed not over the start
    /// is refused.
    #[test]
    fn the_rapids_white_water_is_validated() {
        let water: WaterSettings = ron::from_str(WATER_RON).unwrap();
        assert!(water.rapids.weight > 0.0);
        assert!(water.rapids.validate().is_ok());
        let heavy = RapidsLook {
            weight: 1.5,
            ..RapidsLook::default()
        };
        assert!(heavy.validate().is_err());
        let backwards = RapidsLook {
            from_mps: 2.0,
            full_mps: 1.0,
            ..RapidsLook::default()
        };
        assert!(backwards.validate().is_err());
    }

    /// The shipped files are the defaults written out. If either drifts from
    /// the code, one of them is describing a different ocean, and this is the
    /// test that says which.
    /// `glowing-mushrooms` design 5: the shipped chance of a glowing
    /// mushroom is the one `pbd_core::flora`'s digest pins (0.01); moving it
    /// is a generator version, not an edit to this file.
    #[test]
    fn the_glowing_mushroom_chance_is_pinned() {
        let columns: ColumnSettings =
            ron::from_str(include_str!("../../../assets/config/column.ron")).unwrap();
        assert_eq!(columns.glow_flower_chance, 0.01);
        assert_eq!(ColumnSettings::default().glow_flower_chance, 0.01);
    }

    #[test]
    fn shipped_files_parse_validate_and_agree_with_the_defaults() {
        let water: WaterSettings = ron::from_str(WATER_RON).unwrap();
        water.validate().unwrap();
        assert_eq!(water, WaterSettings::default());
        let weather: WeatherSettings = ron::from_str(WEATHER_RON).unwrap();
        weather.validate().unwrap();
        assert_eq!(weather, WeatherSettings::default());
        let atmosphere: pbd_core::atmosphere::AtmosphereSettings =
            ron::from_str(ATMOSPHERE_RON).unwrap();
        Validated::validate(&atmosphere).unwrap();
        assert_eq!(atmosphere, Default::default());
        let vehicles: pbd_core::vehicle::spec::VehicleSpecs = ron::from_str(VEHICLES_RON).unwrap();
        Validated::validate(&vehicles).unwrap();
        assert_eq!(vehicles, Default::default());
        let fauna: pbd_core::fauna::FaunaSettings = ron::from_str(FAUNA_RON).unwrap();
        Validated::validate(&fauna).unwrap();
        assert_eq!(fauna, Default::default());
        let husbandry: pbd_core::husbandry::HusbandrySettings =
            ron::from_str(pbd_core::husbandry::HUSBANDRY_RON).unwrap();
        Validated::validate(&husbandry).unwrap();
        assert_eq!(husbandry, Default::default());
        let dig: pbd_core::dig::DigSettings = ron::from_str(DIG_RON).unwrap();
        Validated::validate(&dig).unwrap();
        assert_eq!(dig, Default::default());
        let farm: pbd_core::farming::FarmSettings =
            ron::from_str(include_str!("../../../assets/config/farming.ron")).unwrap();
        Validated::validate(&farm).unwrap();
        assert_eq!(farm, Default::default());
        let gather: pbd_core::gather::GatherSettings =
            ron::from_str(include_str!("../../../assets/config/gather.ron")).unwrap();
        Validated::validate(&gather).unwrap();
        assert_eq!(gather, Default::default());
        #[cfg(feature = "desktop")]
        {
            let held: crate::held::HeldSettings = ron::from_str(HELD_RON).unwrap();
            Validated::validate(&held).unwrap();
            assert_eq!(held, Default::default());
            let tree_fx: crate::tree_fx::TreeFxSettings =
                ron::from_str(include_str!("../../../assets/config/tree_fx.ron")).unwrap();
            Validated::validate(&tree_fx).unwrap();
            assert_eq!(tree_fx, Default::default());
        }
    }

    #[test]
    fn a_missing_field_inherits_and_a_present_zero_is_zero() {
        let partial: WaterSettings = ron::from_str("(fog_max: 0.0)").unwrap();
        assert_eq!(partial.fog_max, 0.0);
        assert_eq!(partial.sea, WaterSettings::default().sea);
    }

    #[test]
    fn unknown_fields_and_illegal_values_are_errors() {
        assert!(ron::from_str::<WaterSettings>("(fog_maximum: 0.5)").is_err());
        let bad: WaterSettings = ron::from_str("(fog_max: 1.0)").unwrap();
        assert!(bad.validate().is_err());
        let bad: WeatherSettings = ron::from_str("(wet_fade_tau_s: 0.0)").unwrap();
        assert!(bad.validate().is_err());
        let nan: WaterSettings = ron::from_str("(slope_max: NaN)").unwrap();
        assert!(nan.validate().is_err());
    }

    #[test]
    fn defaults_validate() {
        WaterSettings::default().validate().unwrap();
        WeatherSettings::default().validate().unwrap();
    }

    #[test]
    fn rain_detail_reach_holds_its_fade() {
        let with = |reach_m: f32, fade_m: f32| WeatherSettings {
            rain_detail_reach_m: reach_m,
            rain_detail_fade_m: fade_m,
            ..WeatherSettings::default()
        };
        with(20.0, 4.0).validate().unwrap();
        with(20.0, 0.0).validate().unwrap();
        with(20.0, 20.0).validate().unwrap();
        assert!(with(0.0, 0.0).validate().is_err());
        assert!(with(20.0, 21.0).validate().is_err());
        assert!(with(20.0, -1.0).validate().is_err());
        assert!(with(f32::NAN, 4.0).validate().is_err());
        assert!(with(20.0, f32::NAN).validate().is_err());
    }

    /// `weather-rain` 6.4: the splash knobs validate, and their limits hold.
    #[test]
    fn splash_knobs_validate() {
        let ok = WeatherSettings::default();
        ok.validate().unwrap();
        assert_eq!((ok.splash_slots, ok.splash_droplets), (48, 8));
        let with = |f: &dyn Fn(&mut WeatherSettings)| {
            let mut s = WeatherSettings::default();
            f(&mut s);
            s.validate()
        };
        assert!(with(&|s| s.splash_slots = 0).is_err());
        assert!(with(&|s| s.splash_slots = 65).is_err());
        assert!(with(&|s| s.splash_slots = 24).is_ok());
        assert!(with(&|s| s.splash_droplets = 9).is_err());
        assert!(with(&|s| s.splash_droplets = 0).is_err());
        assert!(with(&|s| s.splash_period_s = 0.0).is_err());
        assert!(with(&|s| s.splash_period_s = f32::NAN).is_err());
        assert!(with(&|s| s.splash_size_m[1] = 0.0).is_err());
        assert!(with(&|s| s.splash_size_m[3] = 0.5).is_err());
        assert!(with(&|s| s.splash_up_mps[0] = -1.0).is_err());
        assert!(with(&|s| s.splash_out_mps[2] = f32::INFINITY).is_err());
        assert!(with(&|s| s.splash_keep[2] = 1.5).is_err());
        assert!(with(&|s| s.splash_alpha = -0.1).is_err());
        assert!(with(&|s| s.splash_keep = [0.0; 3]).is_ok());
    }

    /// `lens-drop-refraction`: past a bend of 2 a drop samples the scene from
    /// outside itself; the rim is a share of light lost; the glint a gain.
    #[test]
    fn the_lens_drops_knobs_hold_their_ranges() {
        let with = |bend: f32, rim: f32, glint: f32| WeatherSettings {
            rain_lens_bend: bend,
            rain_lens_rim: rim,
            rain_lens_glint: glint,
            ..WeatherSettings::default()
        };
        with(0.0, 0.0, 0.0).validate().unwrap();
        with(2.0, 1.0, 3.0).validate().unwrap();
        assert!(with(-0.1, 0.2, 1.0).validate().is_err());
        assert!(with(2.1, 0.2, 1.0).validate().is_err());
        assert!(with(f32::NAN, 0.2, 1.0).validate().is_err());
        assert!(with(0.5, -0.1, 1.0).validate().is_err());
        assert!(with(0.5, 1.1, 1.0).validate().is_err());
        assert!(with(0.5, f32::NAN, 1.0).validate().is_err());
        assert!(with(0.5, 0.2, -0.1).validate().is_err());
        assert!(with(0.5, 0.2, f32::NAN).validate().is_err());
        assert!(with(0.5, 0.2, f32::INFINITY).validate().is_err());
        // Tenebris's unnormalised knob is gone, not silently ignored.
        assert!(ron::from_str::<WeatherSettings>("(rain_lens_refract: 1.7)").is_err());
    }

    /// `space-clouds`: with the shipped settings a column of the shown maps'
    /// median optical depth (7) is drawn mostly opaque; a thin one stays thin.
    #[test]
    fn a_median_cloud_column_is_mostly_opaque() {
        use pbd_core::cloud_puffs::{Layer, Look, Site, puffs_at};
        let s: WeatherSettings = ron::from_str(WEATHER_RON).unwrap();
        let layer = Layer {
            base_radius_m: crate::sky::cloud_radius(),
            thickness_m: crate::sky::CLOUD_THICKNESS,
            spacing_m: s.cloud_puff_spacing_m,
            opacity: s.cloud_puff_opacity,
            deck_floor: s.cloud_deck_floor,
            optical_depth_scale: s.cloud_puff_optical_depth,
        };
        let site = Site {
            direction: bevy::math::Vec3::Y,
            threshold: 0.0,
            size: 0.5,
            seed: 0.0,
        };
        let opacity = |od: f32| {
            let mut out = Vec::new();
            let look = Look {
                cover: 1.0,
                top: 1.0,
                optical_depth: od,
            };
            puffs_at(&site, look, &layer, &mut out);
            out[0].opacity
        };
        assert!(opacity(7.0) >= 0.75, "{}", opacity(7.0));
        assert!(opacity(1.0) < 0.3, "{}", opacity(1.0));
    }
}
