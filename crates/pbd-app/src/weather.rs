//! What the weather is HERE: the rain under the player, and the wetness the
//! ground remembers.
//!
//! Every rain effect (the water cap's ripples, the terrain's wet sheet and
//! rivulets, the lens droplets, the precipitation) reads these numbers and
//! keeps no rain state of its own. Where `rain` comes from is the simulated
//! atmosphere (`crate::atmosphere::Air`), read through `pbd_core::weather`'s
//! seam under the player; when that replaced the stateless field, not one
//! consumer learned anything, which is the one-code-path rule collecting a
//! dividend it was owed a second time.

use crate::atmosphere::Air;
use crate::config::WeatherSettings;
use crate::planet::terrain::terrain_config;
use crate::planet::{PlanetContact, PlanetRenderFrame, planet_radius, surface_height};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::extract_resource::ExtractResource,
};
use pbd_core::weather::{self as field, Precip};

#[derive(Resource, Clone, Copy, Debug, Default, ExtractResource)]
pub struct Weather {
    /// What the sky is doing now, 0..1.
    pub rain: f32,
    /// What the ground remembers, 0..1; follows `rain` on `wet_fade_tau_s`.
    pub wetness: f32,
    /// Cloud cover over the player, 0..1. The sky shader reads it, so the
    /// overcast a player stands under is the same one that is raining on them.
    pub cover: f32,
    /// What is falling here, from `pbd_core::weather::shown_precipitation`:
    /// snow where the air at the ground is at or below freezing.
    pub snowing: bool,
    /// How far what falls has turned to snow, 0..1: follows `snowing` over
    /// `snow_switch_s`, so the water's effects ease out where rain turns to
    /// snow rather than switching. Read through [`Weather::liquid`].
    pub snow_share: f32,
    /// Whether something solid stands over the camera's eye, so the rain in
    /// the sky does not reach it: no drops on the lens and no shower round
    /// it. The column's answer (`PlanetContact::open_to_sky`).
    pub sheltered: bool,
    /// A lightning strike: where it is, body-local metres, and how bright it
    /// is right now; zero between strikes. Lights the clouds, the rain and
    /// the ground.
    pub flash: Vec4,
    /// Where the player is: the body-local unit direction of the active
    /// camera, or zero before there is one. The weather slider brews its
    /// storm here.
    pub here: Vec3,
}

impl Weather {
    /// The rain that is WATER: what wets the ground, runs down the lens and
    /// rings the sea. Snow is precipitation and none of those.
    pub fn liquid(&self) -> f32 {
        self.rain * (1.0 - self.snow_share.clamp(0.0, 1.0))
    }
}

/// What is falling, as the shower draws it: how fast, how long and wide a
/// mark, what colour, and how far it sways. One description for rain and
/// snow, so the near shower and the shafts draw either through one path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    pub speed_mps: f32,
    pub length_m: f32,
    pub half_width_m: f32,
    pub color: [f32; 3],
    pub sway_m: f32,
    /// Opacity at the camera and at the edge of the shower disk. Snow is
    /// opaque where rain is a streak of water, so it keeps its own: at rain's
    /// 0.3 a white flake vanished against grey rock under a grey sky.
    pub alpha_near: f32,
    pub alpha_far: f32,
}

impl Fall {
    /// Rain or snow, off the settings.
    pub fn of(settings: &WeatherSettings, snow: bool) -> Self {
        if snow {
            Fall {
                speed_mps: settings.snow_fall_mps,
                length_m: settings.snow_size_m * 2.0,
                half_width_m: settings.snow_size_m,
                color: settings.snow_color,
                sway_m: settings.snow_sway_m,
                alpha_near: settings.snow_alpha_near,
                alpha_far: settings.snow_alpha_far,
            }
        } else {
            Fall {
                speed_mps: settings.rain_fall_mps,
                length_m: settings.rain_streak_m,
                half_width_m: settings.rain_width_m,
                color: settings.rain_color,
                sway_m: 0.0,
                alpha_near: settings.rain_alpha_near,
                alpha_far: settings.rain_alpha_far,
            }
        }
    }

    /// How far a mark has drifted sideways at `now`, from its own phase.
    fn sway(&self, now: f32, phase: f32) -> f32 {
        self.sway_m * (now * 0.7 + phase * std::f32::consts::TAU).sin()
    }
}

/// How hard a storm the P key and the slider are forcing, 0..1.
///
/// It forces the ATMOSPHERE rather than the rain: the cells round the player
/// are driven toward a storm (`pbd_core::atmosphere::Forcing`), and it rains
/// because the atmosphere then has a storm in it. Released, the storm lives on
/// and drifts with the wind; it is never the whole planet at once.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct StormForcing(pub f32);

/// Seconds of weather run at launch beyond the spin-up: the `--weather-at`
/// harness flag, and nothing else sets it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WeatherEpoch(pub f32);

/// Wetness after `dt` seconds chasing `rain` with e-fold time `tau`. Pure so a
/// test can hold the lag to the configured constant.
pub fn settle_wetness(wetness: f32, rain: f32, dt: f32, tau: f32) -> f32 {
    let blend = 1.0 - (-dt / tau.max(1e-6)).exp();
    (wetness + (rain - wetness) * blend).clamp(0.0, 1.0)
}

/// MEASUREMENT (`weather-rain` R5): `PBD_WEATHER_SCRIPT=<frame>:<event>,...`
/// changes, from the `frame`th frame the weather is sampled on, what reaches
/// the player: `dry` takes the rain away and `rain` gives it back, each eased
/// on the field's own rise and fall (`rain_rise_s`, `rain_fall_s`, as the
/// shown rain builds in and dies away), and `cover` and `open` take the eye
/// as under a roof or out from under it. For capture sequences of the lens,
/// the shower and the ground; nothing else reads it. Each event is logged as
/// `WEATHER_SCRIPT` with the frame log's frame number.
static WEATHER_SCRIPT: std::sync::LazyLock<Vec<(u32, String)>> = std::sync::LazyLock::new(|| {
    std::env::var("PBD_WEATHER_SCRIPT")
        .unwrap_or_default()
        .split(',')
        .filter_map(|step| {
            let (frame, event) = step.trim().split_once(':')?;
            Some((frame.trim().parse().ok()?, event.trim().to_owned()))
        })
        .collect()
});

/// Whether `PBD_WEATHER_SCRIPT` is set: the shower and the lens then log a
/// `WEATHER_TRACE` / `LENS_TRACE` line every quarter second, so a sequence's
/// easing is read off numbers as well as frames.
pub fn weather_scripted() -> bool {
    !WEATHER_SCRIPT.is_empty()
}

/// The script's state: frames sampled, the rain's share let through (eased),
/// whether it is held off, and the cover it forces.
#[derive(Default)]
struct WeatherScript {
    frame: u32,
    share: Option<f32>,
    dry: bool,
    cover: Option<bool>,
}

/// Sample the weather under the player. This is the only place `rain` is set.
#[allow(clippy::too_many_arguments)]
fn sample_field(
    time: Res<Time>,
    atmosphere: Option<Res<crate::config::AtmosphereConfig>>,
    count: Option<Res<crate::loading::FrameCount>>,
    mut script: Local<WeatherScript>,
    air: Res<Air>,
    frame: Res<PlanetRenderFrame>,
    contact: Option<Res<PlanetContact>>,
    structures: Option<Res<crate::walking::Structures>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut weather: ResMut<Weather>,
    mut reported: Local<Option<i32>>,
) {
    // The ACTIVE camera. Walking keeps the flight camera parked and inactive
    // beside its own, and `single()` over both failed every frame on foot, so
    // the field was never sampled while walking and the weather stayed at
    // whatever the launch forcing wrote.
    let Some(camera) = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| transform)
    else {
        return;
    };
    // The column under the player, in the body's own frame: the render frame
    // holds where the body is, and weather is a function of a surface
    // direction, so the camera has to come home before it can be asked.
    let body_local = camera.translation().as_dvec3() - frame.center;
    let Some(direction) = body_local.as_vec3().try_normalize() else {
        return;
    };
    weather.here = direction;
    // What is SHOWN here: the pair of published states mixed by how far the
    // view has come between them (`smooth-weather` decision 3), and the rain
    // as a person sees it, which builds in and dies away (decision 1).
    let shown = &air.shown;
    let (a, b) = (
        field::cloud_cell(shown.from(), direction),
        field::cloud_cell(shown.to(), direction),
    );
    let t = shown.t;
    weather.rain = a.rain + (b.rain - a.rain) * t;
    weather.cover = a.cover + (b.cover - a.cover) * t;
    weather.snowing = falling(&a, &b, t) == Precip::Snow;
    // A world with no air has no weather (`intro-cutscene` 23y, Necromoria):
    // no cover to dim its star or haze its ground, and nothing falls.
    if crate::sky::airless() {
        weather.rain = 0.0;
        weather.cover = 0.0;
        weather.snowing = false;
    }
    // A thin-aired world's fewer clouds (`intro-cutscene` 23y): 1 on Tenebris.
    // Its rain by the square: what little cloud thin air holds rarely rains.
    let thin = crate::sky::cloud_cover();
    weather.rain *= thin * thin;
    weather.cover *= thin;
    // Over the deck nothing is over the eye (`intro-cutscene` design 58): the
    // cover a whole frame is lit under (the sea's sun, the sky, the haze) is
    // the cover over the camera, and above the clouds' tops it is none, so
    // the planet seen from above is lit as its far sphere is, and a cloud
    // cell's edge crossed far over the deck does not dim the whole world.
    if !crate::sky::handover_old() {
        weather.cover *=
            above_deck_share(body_local.length() as f32 - crate::planet::planet_radius());
    }
    let cell = field::CloudCell {
        cover: weather.cover,
        ..b
    };
    // Under rock, or under a roof: a town's roofs are pieces, which the
    // column has never heard of, so a room asks its building.
    let point = body_local.as_vec3();
    weather.sheltered = contact.is_some_and(|contact| !contact.open_to_sky(point))
        || structures.is_some_and(|s| s.0.iter().any(|b| b.shelters(point)));
    if !WEATHER_SCRIPT.is_empty() {
        let script = &mut *script;
        script.frame += 1;
        for (frame, event) in WEATHER_SCRIPT.iter() {
            if *frame != script.frame {
                continue;
            }
            match event.as_str() {
                "dry" => script.dry = true,
                "rain" => script.dry = false,
                "cover" => script.cover = Some(true),
                "open" => script.cover = Some(false),
                other => warn!("PBD_WEATHER_SCRIPT: no event {other}"),
            }
            info!(
                "WEATHER_SCRIPT {event} at frame {}",
                count.as_ref().map_or(0, |c| c.0)
            );
        }
        let target = if script.dry { 0.0 } else { 1.0 };
        let share = script.share.get_or_insert(target);
        let (rise, fall) = atmosphere.as_ref().map_or_else(
            || {
                let d = pbd_core::atmosphere::AtmosphereSettings::default();
                (d.rain_rise_s, d.rain_fall_s)
            },
            |a| (a.0.rain_rise_s, a.0.rain_fall_s),
        );
        let tau = if target > *share { rise } else { fall };
        *share = settle_wetness(*share, target, time.delta_secs(), tau);
        weather.rain *= *share;
        if let Some(cover) = script.cover {
            weather.sheltered = cover;
        }
    }
    // Every twentieth the cover moves, and whenever the eye goes under or out
    // from under rock, so a capture says what weather it was taken under.
    let step = (cell.cover * 20.0).round() as i32 * 2 + i32::from(weather.sheltered);
    if *reported != Some(step) {
        *reported = Some(step);
        info!(
            "Weather here: cover {:.2}, rain {:.2}{}{}",
            cell.cover,
            weather.rain,
            if weather.snowing { ", snow" } else { "" },
            if weather.sheltered { ", sheltered" } else { "" }
        );
    }
}

/// What falls in the mix of two cells: the nearer state's, or the other's
/// where the nearer has nothing falling.
fn falling(a: &field::CloudCell, b: &field::CloudCell, t: f32) -> Precip {
    let (near, far) = if t < 0.5 { (a, b) } else { (b, a) };
    if near.precip == Precip::None {
        far.precip
    } else {
        near.precip
    }
}

fn follow_rain(time: Res<Time>, settings: Res<WeatherSettings>, mut weather: ResMut<Weather>) {
    let snow = if weather.snowing { 1.0 } else { 0.0 };
    weather.snow_share = settle_wetness(
        weather.snow_share,
        snow,
        time.delta_secs(),
        settings.snow_switch_s,
    );
    // Snow does not wet the ground.
    let liquid = weather.liquid();
    weather.wetness = settle_wetness(
        weather.wetness,
        liquid,
        time.delta_secs(),
        settings.wet_fade_tau_s,
    );
}

/// The precipitation round the camera that the rain VOLUME is drawn from:
/// `pbd_core::weather::precipitation_map` on a plane tangent at `anchor`,
/// extracted to the render world and uploaded for the water pass to march.
/// Filled from both states of the shown pair when the camera strays a quarter
/// of the map from the anchor or the pair moves on, and mixed between them
/// every frame (`smooth-weather` decision 3).
#[derive(Resource, Clone, Debug, Default, ExtractResource)]
pub struct RainMap {
    pub anchor: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub cell_m: f32,
    pub size: u32,
    /// Row-major along `v`; negative where it snows.
    pub values: Vec<f32>,
}

/// The rain map of each state of the shown pair, and which pair it is.
#[derive(Default)]
struct RainPair {
    from: Vec<f32>,
    to: Vec<f32>,
    pair: u64,
}

fn fill_rain_map(
    air: Res<Air>,
    settings: Res<WeatherSettings>,
    frame: Res<PlanetRenderFrame>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut map: ResMut<RainMap>,
    mut pair: Local<RainPair>,
) {
    let Some(camera) = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| transform)
    else {
        return;
    };
    let Some(up) = (camera.translation().as_dvec3() - frame.center)
        .as_vec3()
        .try_normalize()
    else {
        return;
    };
    let s = &settings;
    let reach = s.rain_map_size as f32 * s.rain_map_cell_m;
    let strayed = up.angle_between(map.anchor) * planet_radius() > reach * 0.25;
    let reshaped = map.size != s.rain_map_size || map.cell_m != s.rain_map_cell_m;
    let stale = pair.pair != air.shown.pair;
    if map.values.is_empty() || strayed || reshaped || stale {
        if map.values.is_empty() || strayed || reshaped {
            map.anchor = up;
            map.u = up.any_orthonormal_vector();
            map.v = up.cross(map.u);
        }
        map.size = s.rain_map_size;
        map.cell_m = s.rain_map_cell_m;
        let fill = |state: &pbd_core::atmosphere::Atmosphere| {
            field::precipitation_map(
                state,
                map.anchor,
                map.u,
                map.v,
                planet_radius(),
                map.size as usize,
                map.cell_m,
            )
        };
        pair.from = fill(air.shown.from());
        pair.to = fill(air.shown.to());
        pair.pair = air.shown.pair;
    }
    let t = air.shown.t;
    map.values = pair
        .from
        .iter()
        .zip(&pair.to)
        .map(|(a, b)| a + (b - a) * t)
        .collect();
}

/// Lightning: the atmosphere's own strikes (`pbd_core::atmosphere::Strike`),
/// the most recent within reach of the camera, flickering over
/// `lightning_flash_s` from the moment it struck. A strike sits at the cloud
/// base over its cell; its brightness lights the clouds, the rain and the
/// ground.
fn strike_lightning(
    air: Res<Air>,
    sun: Res<crate::sky::Sun>,
    settings: Res<WeatherSettings>,
    mut weather: ResMut<Weather>,
) {
    let dt = air.now.settings.dt_s;
    let since_state = (sun.clock.seconds - air.at_seconds).max(0.0) as f32;
    let reach = (LIGHTNING_REACH_M / planet_radius()).cos();
    let here = weather.here;
    let strike = air
        .now
        .strikes
        .iter()
        .filter(|strike| here != Vec3::ZERO && strike.direction.dot(here) >= reach)
        .map(|strike| {
            let age = (air.now.step.saturating_sub(strike.step)) as f32 * dt + since_state;
            (strike, age)
        })
        .filter(|(_, age)| *age <= settings.lightning_flash_s)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    weather.flash = match strike {
        Some((strike, age)) => (strike.direction * crate::sky::cloud_radius())
            .extend(strike.strength.max(0.4) * field::flicker(age / settings.lightning_flash_s)),
        None => Vec4::ZERO,
    };
}

/// How far from the camera a strike is seen, metres.
const LIGHTNING_REACH_M: f32 = 3_000.0;

/// A lightning bolt: a jagged ribbon from the cloud base at the strike down to
/// the ground under it, its kinks hashed off where it struck so a strike keeps
/// its shape through its flickers. Unlit and over white, so it blooms.
fn push_bolt(quads: &mut Quads, flash: Vec4, ground: f32, right: Vec3) {
    let top = flash.truncate();
    let up = top.normalize();
    let side = right - up * right.dot(up);
    let side = side.try_normalize().unwrap_or(up.any_orthonormal_vector());
    let depth = up.cross(side);
    let height = top.length() - ground;
    let seed = (top.x * 7.1 + top.y * 3.3 + top.z * 5.7).to_bits();
    let color = [
        2.4 * flash.w,
        2.6 * flash.w,
        3.2 * flash.w,
        flash.w.clamp(0.0, 1.0),
    ];
    let mut last = top;
    const KINKS: u32 = 9;
    for k in 1..=KINKS {
        let (angle, spread, _) = streak_seed(seed.wrapping_add(k));
        let t = k as f32 / KINKS as f32;
        let wander = if k == KINKS { 0.0 } else { 18.0 * spread };
        let next =
            up * (top.length() - height * t) + (side * angle.cos() + depth * angle.sin()) * wander;
        quads.push(last, next, side * 0.9, color);
        last = next;
    }
}

/// P cycles the storm forcing through none, half and full, the way Tenebris's
/// weather menu does. It forces the ATMOSPHERE rather than the rain, so a
/// forced storm is a real one: clouds thicken, the sky closes and it rains
/// because the atmosphere has a storm over the player, not because a number
/// was written past it.
fn cycle_rain(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Option<Res<crate::controls::MenuOpen>>,
    mut forcing: ResMut<StormForcing>,
) {
    if menu.is_some_and(|open| open.0) {
        return;
    }
    if keys.just_pressed(KeyCode::KeyP) {
        forcing.0 = match forcing.0 {
            f if f < 0.25 => 0.5,
            f if f < 0.75 => 1.0,
            _ => 0.0,
        };
        info!("Storm forcing {:.1}", forcing.0);
    }
}

/// The near shower: Tenebris's `weather_fx.rs`, on the CPU, as one mesh of
/// camera-facing streak quads rebuilt every frame. Stateless: each streak is
/// hashed to an angle, radius and phase and animated off the clock, so there
/// are no stored particles. Every streak lands on the authoritative surface
/// contact, which is the rendered cap or the sea, whichever is higher, so none
/// is drawn below the waterline or inside the ground.
#[derive(Component)]
struct Shower;

/// One streak's place on the disk and its phase down the column, from its
/// index alone. Pure so a test can hold the layout inside the disk.
pub fn streak_seed(index: u32) -> (f32, f32, f32) {
    let hash = |salt: u32| {
        let mut n = index.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
        n ^= n >> 15;
        n = n.wrapping_mul(0x2c1b_3c6d);
        n ^= n >> 12;
        (n & 0x00ff_ffff) as f32 / 16_777_216.0
    };
    (hash(1) * std::f32::consts::TAU, hash(2).sqrt(), hash(3))
}

/// Fade over the top and bottom `fraction` of the column, so the loop back to
/// the cloud and the cull at the surface never read as a pop.
pub fn column_fade(fallen: f32, fraction: f32) -> f32 {
    let edge = fraction.clamp(1e-3, 0.5);
    (fallen / edge).clamp(0.0, 1.0) * ((1.0 - fallen) / edge).clamp(0.0, 1.0)
}

fn spawn_shower(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Born with one degenerate triangle rather than no vertices: a mesh with
    // nothing in it has nothing to allocate on the GPU, and the first real
    // rebuild must replace a buffer, not create one.
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
    commands.spawn((
        Name::new("Near shower"),
        Shower,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            ..default()
        })),
        Transform::IDENTITY,
        // The mesh is rebuilt around the camera every frame; a bound computed
        // once from its first contents would cull it the moment the camera moved.
        bevy::camera::visibility::NoFrustumCulling,
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
    ));
}

/// Whether rain is drawn at all from a camera `altitude` metres above the
/// GROUND under it: the streaks, the shafts and the drops on the lens. Above
/// `rain_lod_alt_m` a streak is sub-pixel and the storm reads through the
/// volume, the clouds and the haze. ONE gate, which the lens asks too.
pub fn rain_drawn_at(altitude: f32, settings: &WeatherSettings) -> bool {
    altitude <= settings.rain_lod_alt_m
}

/// How high a body-local point is above the ground under it, off the height
/// field, which both worlds can ask. The ground, not the sea: measured from sea
/// level the gate took every flake off a snowfield on a mountain 220 m up.
pub fn height_above_ground(point: Vec3) -> f32 {
    let Some(direction) = point.try_normalize() else {
        return 0.0;
    };
    point.length() - (planet_radius() + surface_height(direction).max(0.0))
}

/// How a raining cell at `distance` metres is drawn: the share of its streaks
/// kept and their opacity. Streaks thin toward `rain_lod_far_frac` across the
/// detail range and fade out over the blend band ending at it, where the rain
/// VOLUME has long since taken over the distance, so the handover never pops.
/// Opacity falls from `rain_alpha_near` toward `rain_alpha_far` with distance.
/// Pure so a test can hold the fade.
pub fn cell_lod(distance: f32, settings: &WeatherSettings) -> CellLod {
    let s = settings;
    let detail = s.rain_detail_range_m.max(1.0);
    let near = (1.0 - distance / detail).clamp(0.0, 1.0);
    let alpha = s.rain_alpha_far + (s.rain_alpha_near - s.rain_alpha_far) * near;
    let blend = s.rain_lod_blend_m.max(1.0);
    let out = ((distance - (detail - blend)) / blend).clamp(0.0, 1.0);
    let keep = (s.rain_lod_far_frac + (1.0 - s.rain_lod_far_frac) * near) * (1.0 - out);
    CellLod {
        streak_share: keep.clamp(0.0, 1.0),
        streak_alpha: alpha * (1.0 - out),
    }
}

/// See [`cell_lod`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellLod {
    pub streak_share: f32,
    pub streak_alpha: f32,
}

/// One cell streak's offset across its cell (two numbers in -0.5..0.5) and its
/// phase down the column, from the cell and the streak's index alone.
fn cell_streak_seed(row: u32, column: u32, index: u32) -> (f32, f32, f32) {
    let (a, b, c) = streak_seed(
        index.wrapping_mul(0x27d4_eb2f)
            ^ row.wrapping_mul(0x1656_67b1)
            ^ column.wrapping_mul(0x9e37_79b9),
    );
    (a / std::f32::consts::TAU - 0.5, b * b - 0.5, c)
}

/// The terrain shader's day curve: `smoothstep` over these two sun
/// elevations, and the share of the sky fill a face keeps at night. Written
/// here because the rain is drawn by an unlit CPU mesh that has to take the
/// same light as the ground; `the_rain_takes_the_grounds_day_curve` reads the
/// shader and holds it to these numbers.
const DAY_FROM: f32 = -0.13;
const DAY_TO: f32 = 0.20;
const NIGHT_FILL: f32 = 0.12;

/// How brightly rain is lit, 0..1: the diffuse sky the ground takes, which is
/// the day curve over a night floor, dimmed by the overcast's
/// `overcast_amb_dim`. Rain is lit by the sky around it and never by the sun
/// through the cloud it is falling out of, so there is no direct term.
/// Pure so a test can hold night, noon and a storm.
pub fn rain_light(sun_elevation: f32, cover: f32, settings: &WeatherSettings) -> f32 {
    let t = ((sun_elevation - DAY_FROM) / (DAY_TO - DAY_FROM)).clamp(0.0, 1.0);
    let daylight = t * t * (3.0 - 2.0 * t);
    let fill = NIGHT_FILL + (1.0 - NIGHT_FILL) * daylight;
    fill * (1.0 - cover.clamp(0.0, 1.0) * settings.overcast_amb_dim)
}

/// A `weather.ron` colour lit by `light` with an alpha, as the mesh's LINEAR
/// vertex colour. The file's colours are Tenebris's, authored as display
/// values for a renderer that writes them straight to the screen; taken as
/// linear they come out far lighter here, and grey rain reads as white. The mesh is unlit, so the light is applied here or nowhere: without
/// it a night storm glowed at noon's grey against a black sky.
fn vertex_color(display: [f32; 3], light: Vec3, alpha: f32) -> [f32; 4] {
    let linear = LinearRgba::from(Srgba::rgb(display[0], display[1], display[2]));
    let light = light.clamp(Vec3::ZERO, Vec3::ONE);
    [
        linear.red * light.x,
        linear.green * light.y,
        linear.blue * light.z,
        alpha.clamp(0.0, 1.0),
    ]
}

/// How brightly rain is lit under the new lighting model (`weather-rain` R1;
/// owner, 2026-11-16: the bright blue lines): the light a standing face takes
/// from the sky at the camera, the sky's nine coefficients for the sun's
/// elevation sine `e` mixed by the `cover` (`lighting-model` L2, as the
/// ground's `sh_irradiance`), averaged over four bearings. Rain is lit by the
/// sky round it and never by the sun through the cloud it falls out of.
/// `rain_light`'s curve was the old model's, and under a full deck it lit a
/// streak for a sky twice as bright as the one the ground now has.
pub fn rain_sky_light(e: f32, cover: f32) -> Vec3 {
    let sh = crate::planet::sky_sh_pair(e);
    let cover = cover.clamp(0.0, 1.0);
    let coeffs: [[f32; 3]; 9] =
        std::array::from_fn(|k| sh[k].lerp(sh[k + 9], cover).truncate().to_array());
    let mut sum = Vec3::ZERO;
    for n in [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ] {
        sum += Vec3::from_array(pbd_core::sky_light::sh_irradiance(&coeffs, n)).max(Vec3::ZERO);
    }
    sum * 0.25
}

/// The shower mesh under construction: camera-facing quads, one colour each.
#[derive(Default)]
struct Quads {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Quads {
    /// A quad `half` either side of the segment from `top` down to `bottom`.
    fn push(&mut self, top: Vec3, bottom: Vec3, half: Vec3, color: [f32; 4]) {
        self.push_span(top, bottom, -half, half, [color, color]);
    }

    /// The strip between offsets `from` and `to` across the segment, each side
    /// its own colour.
    fn push_span(&mut self, top: Vec3, bottom: Vec3, from: Vec3, to: Vec3, colors: [[f32; 4]; 2]) {
        let first = self.positions.len() as u32;
        self.positions.extend([
            (top + from).to_array(),
            (top + to).to_array(),
            (bottom + to).to_array(),
            (bottom + from).to_array(),
        ]);
        self.colors
            .extend([colors[0], colors[1], colors[1], colors[0]]);
        self.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
}

/// Everything the shower mesh is built from this frame.
struct ShowerFrame<'a> {
    settings: &'a WeatherSettings,
    contact: &'a PlanetContact,
    eye: Vec3,
    up: Vec3,
    right: Vec3,
    now: f32,
    /// How brightly the rain is lit at the camera: `rain_sky_light` under the
    /// new model, `rain_light` under today's.
    light: Vec3,
    /// How much of the near shower is out in the open, 0..1, eased
    /// (`ShowerOpen`).
    open: f32,
}

/// The near shower's share left open, following `!sheltered` on
/// `SHOWER_OPEN_TAU_S` (`weather-rain` R4): walking under a roof thins the
/// disk of streaks round the eye over a moment, not in one frame.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ShowerOpen(pub f32);

impl Default for ShowerOpen {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The e-fold of `ShowerOpen`, seconds: the streaks round the eye are in the
/// open or not as fast as one walks under a roof.
const SHOWER_OPEN_TAU_S: f32 = 0.4;

/// The near shower: a dense disk of streaks round the camera while it is
/// raining or snowing HERE: streaks, or flakes that sway.
fn near_shower(frame: &ShowerFrame, rain: f32, snow: bool, quads: &mut Quads) {
    let s = frame.settings;
    let fall = Fall::of(s, snow);
    // Snow falls twenty times slower than rain, so far fewer flakes cross the
    // view at any moment; it takes more of them to read as a snowfall.
    let density = if snow { s.snow_density } else { 1.0 };
    let count = (s.shower_max_streaks as f32 * rain * density) as usize;
    let reference = if frame.up.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let t1 = reference.cross(frame.up).normalize();
    let t2 = frame.up.cross(t1);
    let column = s.shower_column_m.max(1.0);
    for index in 0..count as u32 {
        let (angle, spread, phase) = streak_seed(index);
        let distance = spread * s.shower_radius_m;
        let mark = frame.eye + (t1 * angle.cos() + t2 * angle.sin()) * distance;
        let direction = mark.normalize();
        let base = direction * frame.contact.sample(direction).radius;
        let fallen = (frame.now * fall.speed_mps / column + phase).rem_euclid(1.0);
        let top =
            base + frame.up * (column * (1.0 - fallen)) + frame.right * fall.sway(frame.now, phase);
        let alpha = fall.alpha_near
            * column_fade(fallen, 0.15)
            * (1.0 - spread * (1.0 - fall.alpha_far / fall.alpha_near.max(1e-3)));
        // A streak passing a metre from the eye is a bar across the screen,
        // not a raindrop; fade the ones that close out.
        let near = (top.distance(frame.eye) - 1.0).clamp(0.0, 3.0) / 3.0;
        // Each streak's own share of the shower left open (`weather-rain` R4):
        // under cover the disk thins streak by streak over a moment rather
        // than going in one frame.
        if phase >= frame.open {
            continue;
        }
        let color = vertex_color(fall.color, frame.light, alpha * near);
        quads.push(
            top,
            top - frame.up * fall.length_m,
            frame.right * fall.half_width_m,
            color,
        );
    }
}

/// The lattice cells near `up` where rain is shown, each with the rain seen
/// there mixed between the shown pair (`smooth-weather` decision 3), in row
/// then column order.
fn shown_rain_cells(
    shown: &crate::atmosphere::Shown,
    up: Vec3,
    cell_angle: f32,
    range_angle: f32,
) -> Vec<field::RainCell> {
    let mut cells: std::collections::BTreeMap<(u32, u32), (field::RainCell, f32, f32)> =
        std::collections::BTreeMap::new();
    for (k, state) in [shown.from(), shown.to()].into_iter().enumerate() {
        for cell in field::raining_cells(state, up, cell_angle, range_angle) {
            let entry = cells
                .entry((cell.row, cell.column))
                .or_insert((cell, 0.0, 0.0));
            if k == 0 {
                entry.1 = cell.rain;
            } else {
                entry.2 = cell.rain;
                if shown.t >= 0.5 {
                    entry.0.precip = cell.precip;
                }
            }
        }
    }
    cells
        .into_values()
        .filter_map(|(mut cell, a, b)| {
            cell.rain = a + (b - a) * shown.t;
            (cell.rain > field::RAIN_SEEN_MIN).then_some(cell)
        })
        .collect()
}

/// Rain near: every cell of the body-fixed lattice inside the detail range
/// where rain is shown, as shafts of streaks falling from the cloud base to
/// the ground, as many as the rain there. Tenebris's `draw_distant_shafts`,
/// on our lattice. Beyond it the rain is the volume the water pass marches
/// (`RainMap`).
fn cell_shafts(frame: &ShowerFrame, shown: &crate::atmosphere::Shown, quads: &mut Quads) {
    let s = frame.settings;
    let cell_angle = s.rain_cell_m / planet_radius();
    let range_angle = s.rain_detail_range_m / planet_radius();
    let cells = shown_rain_cells(shown, frame.up, cell_angle, range_angle);
    let cloud_base = crate::sky::cloud_radius();
    let per_cell = s.rain_cell_density * s.rain_cell_m * s.rain_cell_m;
    let mut streaks = 0u32;
    for cell in cells {
        let up = cell.direction;
        let base_r = frame.contact.sample(up).radius;
        let height = cloud_base - base_r;
        if height < 2.0 {
            continue;
        }
        let base = up * base_r;
        let distance = base.distance(frame.eye);
        if distance > s.rain_detail_range_m {
            continue;
        }
        let lod = cell_lod(distance, s);
        // Square to the cell's own up and to the camera's line of sight: the
        // streaks spread across the cell along this, turned to the eye.
        let across = up
            .cross(base - frame.eye)
            .try_normalize()
            .unwrap_or(frame.right);
        // The rain seen thins a shaft as it builds in and dies away, as it
        // thins the shower round the camera.
        let count = (per_cell * lod.streak_share * cell.rain).round() as u32;
        if count == 0 || lod.streak_alpha <= 0.001 {
            continue;
        }
        let t1 = across;
        let t2 = up.cross(t1);
        let fall = Fall::of(s, cell.precip == Precip::Snow);
        // Widened with distance only: at the camera a shaft streak is a near
        // shower streak, and six times one reads as a pole.
        let widen = 1.0
            + (s.rain_cell_width_mult - 1.0) * (distance / s.rain_detail_range_m.max(1.0)).min(1.0);
        let half = across * (fall.half_width_m * widen);
        for index in 0..count {
            if streaks >= s.rain_max_cell_streaks {
                return;
            }
            let (u, v, phase) = cell_streak_seed(cell.row, cell.column, index);
            let foot = base + (t1 * u + t2 * v) * s.rain_cell_m;
            // A cell is fixed to the body, so its clearance is constant and so
            // is this rate. Tenebris's cells drift with the clouds, and keying
            // the rate to a clearance that changed every frame ran its drops
            // backwards; that cannot happen on a lattice that does not move.
            let fallen = (frame.now * fall.speed_mps / height.max(1.0) + phase).rem_euclid(1.0);
            let top = foot + up * (height * (1.0 - fallen)) + t1 * fall.sway(frame.now, phase);
            let alpha = lod.streak_alpha * column_fade(fallen, 0.15);
            quads.push(
                top,
                top - up * fall.length_m,
                half,
                vertex_color(fall.color, frame.light, alpha),
            );
            streaks += 1;
        }
    }
}

/// `PBD_PASS_OFF=shower`: a pricing instrument (`frame-budget` 4.2), beside
/// the composite's `rain`, `lens` and `mist`. The shower is built empty, so a
/// run says what the near streaks cost on the CPU and the GPU.
static SHOWER_OFF: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
    std::env::var("PBD_PASS_OFF").is_ok_and(|list| list.split(',').any(|p| p.trim() == "shower"))
});

#[allow(clippy::too_many_arguments)]
fn rebuild_shower(
    time: Res<Time>,
    lighting: Res<crate::config::LightingSettings>,
    mut open: ResMut<ShowerOpen>,
    sun: Res<crate::sky::Sun>,
    air: Res<Air>,
    settings: Res<WeatherSettings>,
    weather: Res<Weather>,
    frame: Res<PlanetRenderFrame>,
    contact: Option<Res<PlanetContact>>,
    eye_water: Option<Res<crate::planet::EyeWaterState>>,
    water_settings: Option<Res<crate::config::WaterSettings>>,
    mut meshes: ResMut<Assets<Mesh>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut showers: Query<(Entity, &mut Transform, &Mesh3d, &mut Visibility), With<Shower>>,
    mut commands: Commands,
) {
    // Walking keeps the flight camera parked and inactive beside its own;
    // the shower follows whichever one is drawing.
    let active = cameras
        .iter()
        .find(|(_, camera)| camera.is_active)
        .map(|(transform, _)| transform);
    let (Some(camera), Some(contact)) = (active, contact) else {
        return;
    };
    let Ok((entity, mut transform, mesh, mut visibility)) = showers.single_mut() else {
        return;
    };
    let center = frame.center.as_vec3();
    transform.translation = center;
    let eye = camera.translation() - center;
    let radius = eye.length();
    let up = eye / radius.max(1e-3);
    // No rain at all from under the sea or above the altitude gate. Under
    // ROCK, no shower round the camera - it is dry there - but the rain
    // outside still draws: it stands on the surface, the rock hides it from
    // inside a cave, and from a cave mouth it is the rain you are sheltering
    // from. Whether the eye is under rock is the column's answer, read off
    // `Weather` so the lens and the shower cannot disagree about it.
    // Under a river or a pool too: the column's water at the eye
    // (`ocean-environments` B17).
    let submerged = crate::planet::eye_under_water(
        eye,
        eye_water.as_deref(),
        planet_radius() - water_settings.as_ref().map_or(0.5, |s| s.depth_offset_m),
    );
    let drawn = radius >= 1.0
        && !submerged
        && !*SHOWER_OFF
        && rain_drawn_at(height_above_ground(eye), &settings);
    let Some(mesh) = meshes.get_mut(&mesh.0) else {
        return;
    };
    let reference = if up.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let mut right = camera.right().as_vec3();
    right -= up * right.dot(up);
    let right = right
        .try_normalize()
        .unwrap_or_else(|| reference.cross(up).normalize());
    let shower = ShowerFrame {
        settings: &settings,
        contact: &contact,
        eye,
        up,
        right,
        now: time.elapsed_secs(),
        light: if lighting.new_model_on() {
            rain_sky_light(sun.elevation(up), weather.cover)
        } else {
            Vec3::splat(rain_light(sun.elevation(up), weather.cover, &settings))
        },
        open: {
            let target = if weather.sheltered { 0.0 } else { 1.0 };
            open.0 = settle_wetness(open.0, target, time.delta_secs(), SHOWER_OPEN_TAU_S);
            // Settled within a hair counts as there, so a still eye is not
            // left with one streak in a thousand missing.
            if (open.0 - target).abs() < 0.002 {
                open.0 = target;
            }
            open.0
        },
    };
    let mut quads = Quads::default();
    if weather.flash.w > 0.0 {
        let strike = weather.flash.truncate().normalize();
        push_bolt(
            &mut quads,
            weather.flash,
            contact.sample(strike).radius,
            right,
        );
    }
    if drawn {
        if shower.open > 0.0 {
            near_shower(&shower, weather.rain, weather.snowing, &mut quads);
        }
        cell_shafts(&shower, &air.shown, &mut quads);
    }
    if weather_scripted() {
        let now = time.elapsed_secs();
        if (now * 4.0).floor() != ((now - time.delta_secs()) * 4.0).floor() {
            info!(
                "WEATHER_TRACE t {now:.2} rain {:.3} wetness {:.3} sheltered {} shower_open {:.3} streaks {}",
                weather.rain,
                weather.wetness,
                weather.sheltered,
                shower.open,
                quads.indices.len() / 6
            );
        }
    }
    *visibility = if quads.positions.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    // The bound follows the streaks: a bound computed once from the mesh's
    // first contents would sit at the planet's centre and cull the shower on
    // the GPU whatever the CPU-side culling was told.
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &quads.positions {
        low = low.min(Vec3::from_array(*p));
        high = high.max(Vec3::from_array(*p));
    }
    if quads.positions.is_empty() {
        low = eye;
        high = eye;
    }
    commands
        .entity(entity)
        .insert(Aabb::from_min_max(low, high));
    // Normals are not optional for a standard-material mesh: without the
    // attribute the varying is never written and the fragment comes out NaN,
    // which blends to nothing. The scene's star mesh learned the same thing.
    let normals = vec![up.to_array(); quads.positions.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, quads.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, quads.colors);
    mesh.insert_indices(Indices::U32(quads.indices));
}

/// Open the world's atmosphere: the save's state if there is one, a new one
/// spun up if not, then `--weather-at`'s extra run. A capture (the clock
/// pinned) steps in place from here on.
fn open_air(
    mut commands: Commands,
    config: Res<crate::config::AtmosphereConfig>,
    sun: Res<crate::sky::Sun>,
    epoch: Res<WeatherEpoch>,
    save: Option<Res<crate::saves::WorldSave>>,
) {
    let saved = save.as_ref().and_then(|save| save.weather.clone());
    let mut air = Air::open(
        config.0,
        terrain_config().seed,
        saved.as_deref(),
        sun.clock.seconds,
    );
    air.in_place = !sun.running;
    if epoch.0 > 0.0 {
        let steps = (epoch.0 / config.0.dt_s).ceil() as u32;
        air.run(steps, &[]);
    }
    commands.insert_resource(air);
}

/// The weather's own frame: where `rain`, `wetness` and the shower are
/// settled. What reads them after (the rain splashes) runs after this.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WeatherSystems;

pub struct WeatherPlugin {
    /// Rain intensity at launch, 0..1.
    pub rain: f32,
    /// Seconds the weather field starts at; see [`WeatherEpoch`].
    pub weather_at: f32,
}

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        // `--rain` is a storm FORCING now, not a rain level: it asks the field
        // for weather rather than overriding it, so the same one path decides
        // what the sky is doing whether or not a flag was passed.
        let forcing = self.rain.clamp(0.0, 1.0);
        app.insert_resource(Weather {
            rain: forcing,
            // Launching into rain starts with wet ground; a capture at frame 60
            // should not be waiting on a 1.6 s fade.
            wetness: forcing,
            cover: forcing,
            snowing: false,
            snow_share: 0.0,
            sheltered: false,
            flash: Vec4::ZERO,
            here: Vec3::ZERO,
        })
        .insert_resource(StormForcing(forcing))
        .init_resource::<ShowerOpen>()
        .insert_resource(WeatherEpoch(self.weather_at))
        .init_resource::<RainMap>()
        .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
            RainMap,
        >::default())
        .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
            Weather,
        >::default())
        .init_resource::<crate::overlay::OverlayMode>()
        .add_systems(Startup, (spawn_shower, open_air))
        .add_systems(
            Update,
            (
                sample_field,
                crate::atmosphere::warm_capture,
                crate::atmosphere::advance_air,
                crate::atmosphere::blend_air,
                crate::overlay::fill_overlay,
                follow_rain,
                cycle_rain,
                fill_rain_map,
                strike_lightning,
                rebuild_shower,
            )
                .chain()
                .in_set(WeatherSystems),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_stay_inside_the_disk_and_fade_at_both_ends_of_the_column() {
        for index in 0..2000 {
            let (angle, spread, phase) = streak_seed(index);
            assert!((0.0..=std::f32::consts::TAU).contains(&angle));
            assert!((0.0..=1.0).contains(&spread));
            assert!((0.0..1.0).contains(&phase));
        }
        // Distinct streaks land in distinct places.
        assert_ne!(streak_seed(1), streak_seed(2));
        assert_eq!(column_fade(0.0, 0.15), 0.0);
        assert_eq!(column_fade(1.0, 0.15), 0.0);
        assert_eq!(column_fade(0.5, 0.15), 1.0);
        assert!((column_fade(0.075, 0.15) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_rain_takes_the_grounds_day_curve() {
        // The shader the curve is transcribed from, read as shipped.
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        assert!(
            shader.contains(&format!(
                "smoothstep({DAY_FROM:.2},{DAY_TO:.2},sun_elevation)"
            )),
            "the terrain's day curve moved; move DAY_FROM and DAY_TO with it"
        );
        assert!(
            shader.contains(&format!("var night = {NIGHT_FILL:.2};")),
            "the terrain's night fill moved; move NIGHT_FILL with it"
        );
        let s = WeatherSettings::default();
        assert!(
            (rain_light(1.0, 0.0, &s) - 1.0).abs() < 1e-6,
            "clear noon is full light"
        );
        assert!(
            (rain_light(-1.0, 0.0, &s) - NIGHT_FILL).abs() < 1e-6,
            "night is the floor"
        );
        let storm_noon = rain_light(1.0, 1.0, &s);
        assert!((storm_noon - (1.0 - s.overcast_amb_dim)).abs() < 1e-6);
        assert!(
            rain_light(-1.0, 1.0, &s) < 0.07,
            "a night storm's rain is near black"
        );
    }

    #[test]
    fn no_rain_and_no_lens_drops_above_the_altitude_gate() {
        let s = WeatherSettings::default();
        assert!(rain_drawn_at(0.0, &s));
        assert!(rain_drawn_at(s.rain_lod_alt_m, &s));
        assert!(!rain_drawn_at(s.rain_lod_alt_m + 0.5, &s));
        // The coast capture that showed drops on the glass was 420 m up.
        assert!(!rain_drawn_at(420.0, &s));
    }

    #[test]
    fn a_cells_streaks_fade_out_across_the_detail_range_without_a_pop() {
        let s = WeatherSettings::default();
        let near = cell_lod(0.0, &s);
        assert!((near.streak_share - 1.0).abs() < 1e-6);
        assert!((near.streak_alpha - s.rain_alpha_near).abs() < 1e-6);
        assert_eq!(cell_lod(s.rain_detail_range_m, &s).streak_share, 0.0);
        let mut last = near;
        let mut d = 0.0;
        while d < s.rain_detail_range_m {
            d += 0.5;
            let next = cell_lod(d, &s);
            assert!(
                (next.streak_share - last.streak_share).abs() < 0.02,
                "streaks pop at {d} m"
            );
            assert!(
                (next.streak_alpha - last.streak_alpha).abs() < 0.02,
                "alpha pops at {d} m"
            );
            last = next;
        }
    }

    #[test]
    fn wetness_lags_rain_by_the_configured_time_constant() {
        let tau = 1.6;
        let mut wet = 0.0;
        for _ in 0..16 {
            wet = settle_wetness(wet, 1.0, 0.1, tau);
        }
        // One e-fold: 1 - 1/e.
        assert!((wet - 0.632).abs() < 0.01, "wetness after tau was {wet}");
        let mut dry = 1.0;
        for _ in 0..80 {
            dry = settle_wetness(dry, 0.0, 0.1, tau);
        }
        assert!(dry < 0.01, "five e-folds should be dry, got {dry}");
        assert_eq!(settle_wetness(0.5, 0.5, 100.0, tau), 0.5);
        assert_eq!(settle_wetness(0.3, 1.0, 0.0, tau), 0.3);
    }

    /// Where rain turns to snow (`rain-matches-map`: "no rain in the cold
    /// regions, snow only please"), the water's effects (everything that
    /// reads `liquid`: the lens, the rings, the rain fog, the wet ground)
    /// ease out over `snow_switch_s` and are gone once it is snow, and come
    /// back the same way.
    #[test]
    fn rain_gives_way_to_snow_over_the_switch_time() {
        let mut app = App::new();
        app.insert_resource(WeatherSettings::default())
            .insert_resource(Time::<()>::default())
            .insert_resource(Weather {
                rain: 1.0,
                snowing: true,
                ..default()
            })
            .add_systems(Update, follow_rain);
        let tau = WeatherSettings::default().snow_switch_s;
        let mut seen = Vec::new();
        for _ in 0..(tau * 10.0 * 10.0) as u32 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            seen.push(app.world().resource::<Weather>().liquid());
        }
        assert!(
            seen[0] > 0.9,
            "the water does not vanish at once: {}",
            seen[0]
        );
        let at_tau = seen[(tau * 10.0) as usize - 1];
        assert!(
            (at_tau - (-1.0f32).exp()).abs() < 0.05,
            "one e-fold: {at_tau}"
        );
        assert!(*seen.last().unwrap() < 1e-3, "snow is not water");
        assert!(seen.windows(2).all(|w| w[1] <= w[0]), "it only eases out");
        let full = Weather {
            rain: 1.0,
            snow_share: 1.0,
            ..default()
        };
        assert_eq!(full.liquid(), 0.0);
    }

    /// `weather-rain` R1: under a full deck at noon the rain is lit by the
    /// sky a standing face takes, which is darker than the old model's curve
    /// lit it; and no channel is negative or past one at noon, clear.
    #[test]
    fn the_rain_takes_the_sky_a_standing_face_takes() {
        let s = WeatherSettings::default();
        let storm = rain_sky_light(1.0, 1.0);
        assert!(
            storm.max_element() < rain_light(1.0, 1.0, &s),
            "a storm's streak lit at {storm} against the old curve's {}",
            rain_light(1.0, 1.0, &s)
        );
        let clear = rain_sky_light(1.0, 0.0);
        assert!(clear.min_element() >= 0.0 && clear.max_element() <= 1.0);
        assert!(rain_sky_light(-0.5, 1.0).max_element() < storm.max_element());
    }
}

/// How much of the cover under the camera is over it, by its height over the
/// sea (`intro-cutscene` design 58): all of it under the clouds' base, none
/// over their tops, and in the layer as much as lies over the eye.
pub fn above_deck_share(altitude_m: f32) -> f32 {
    let base = crate::sky::cloud_radius() - crate::planet::planet_radius();
    1.0 - smoothstep_f(base, base + crate::sky::CLOUD_THICKNESS, altitude_m)
}

fn smoothstep_f(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod deck_tests {
    use super::*;

    /// `intro-cutscene` design 58: under the clouds the cover is over the
    /// eye; over their tops none is, eased through the layer.
    #[test]
    fn over_the_deck_no_cover_is_over_the_eye() {
        let base = crate::sky::cloud_radius() - crate::planet::planet_radius();
        let top = base + crate::sky::CLOUD_THICKNESS;
        assert_eq!(above_deck_share(0.0), 1.0);
        assert_eq!(above_deck_share(base), 1.0);
        assert_eq!(above_deck_share(top), 0.0);
        assert_eq!(above_deck_share(3_000.0), 0.0);
        let mid = above_deck_share(0.5 * (base + top));
        assert!((mid - 0.5).abs() < 1e-3, "{mid}");
        let mut last = 1.0;
        for h in 0..1000 {
            let s = above_deck_share(h as f32);
            assert!(s <= last + 1e-6);
            last = s;
        }
    }
}
