//! Bevy material integration for the prototype's planetary atmosphere.
//!
//! Planet terrain/ocean are owned by `planet`; this shell contributes sky,
//! orbital haze and sparse clouds. Camera and sphere positions use the same
//! local world frame. See `docs/tenebris-comparison.md` for visual provenance.
use crate::config::{WaterSettings, WeatherSettings};
use crate::planet::{PlanetRenderFrame, update_planet_frame};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType,
        SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

pub use crate::planet::planet_radius;
// The shell keeps the ratio it was tuned at (1.2 R, which the scattering
// scale height is normalized against); the clouds sit 300 m up, twice the
// ~150 m summits, and the shell clears them by a wide margin.
/// The radius the shell's sphere mesh is made at: Tenebris's shell, scaled
/// to the live planet's by its transform.
const SHELL_MESH_RADIUS: f32 = crate::planet::TENEBRIS_RADIUS * 1.2;

/// The atmosphere shell's radius: the live planet's times one and its
/// world's shell share ([`SkyLook::shell`]; Tenebris's 0.2, so 1.2 R).
pub fn atmosphere_radius() -> f32 {
    planet_radius() * (1.0 + shell_share())
}

/// Tenebris's air shell: a fifth of the radius over the ground.
pub const TENEBRIS_SHELL: f32 = 0.2;

/// The world being drawn's shell share and cloud cover multiplier
/// ([`SkyLook`]), as bits: read from threads with no world (the weather maps)
/// and from free functions ([`atmosphere_radius`]).
static SHELL_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3e4c_cccd);
static COVER_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// The air shell's share of the radius of the world being drawn.
pub fn shell_share() -> f32 {
    f32::from_bits(SHELL_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// The multiplier on the weather's cloud cover (and, squared, its rain) of
/// the world being drawn (`intro-cutscene` 23y: Metropoline's thin air): 1 on Tenebris.
pub fn cloud_cover() -> f32 {
    f32::from_bits(COVER_BITS.load(std::sync::atomic::Ordering::Relaxed))
}
/// The cloud base's radius: 300 m over the live planet's sea.
pub fn cloud_radius() -> f32 {
    planet_radius() + 300.0
}
/// The tallest a cloud stands above its base. The clouds are a marched layer
/// between `cloud_radius()` and this much above it, and each place's own cloud
/// reaches a share of it that the weather map gives (`cloud_top`): a storm
/// towers to the full 450 m and a stratus deck lies in the bottom third. The
/// tops stay under the atmosphere shell (960 m up) with room to spare.
pub const CLOUD_THICKNESS: f32 = 450.0;
/// The world's clock and the one sun direction derived from it.
///
/// It was a `const` that six call sites each normalised their own copy of -
/// the sky, the water, the terrain, the scene's directional light, the capture
/// harness. One resource now, advanced in one place, read everywhere: a fact
/// written six times is a fact five of them eventually have wrong, and a sun
/// that MOVES is exactly the kind of fact that finds them.
#[derive(Resource, Clone, Copy, Debug, bevy::render::extract_resource::ExtractResource)]
pub struct Sun {
    pub clock: pbd_core::daylight::Clock,
    /// Whether the clock advances. A capture pins the hour instead, or the
    /// picture is a different one every run.
    pub running: bool,
}

impl Default for Sun {
    fn default() -> Self {
        Self {
            clock: pbd_core::daylight::Clock::default(),
            running: true,
        }
    }
}

impl Sun {
    /// The direction toward the sun, in the planet's frame: the fixed sun
    /// carried in by the planet's spin, which is the core's one rotation.
    pub fn direction(&self) -> Vec3 {
        self.clock.sun()
    }

    /// What carries anything fixed in the system frame - the star field, the
    /// moon's orbit - into the planet's frame this frame. The same rotation
    /// the sun direction is made of, so the sky turns as one.
    pub fn sky_rotation(&self) -> Quat {
        self.clock.sky_from_system()
    }

    /// How high the sun stands over a point, as a cosine. Positive is day.
    pub fn elevation(&self, up: Vec3) -> f32 {
        self.direction().dot(up.normalize_or(Vec3::Y))
    }
}

/// Advance the clock. One writer, so the hour cannot differ between systems
/// inside a frame.
pub fn run_clock(
    time: Res<Time>,
    mut sun: ResMut<Sun>,
    sped: Option<Res<ClockRate>>,
    speed: Option<Res<TimeSpeed>>,
    mut rate: Local<Option<f32>>,
) {
    if sun.running {
        let own = *rate.get_or_insert_with(|| clock_runs().unwrap_or(1.0));
        let player = speed.map_or(1.0, |s| s.0);
        let rate = sped.map_or(own * player, |s| s.0);
        sun.clock.advance(time.delta_secs() * rate);
    }
}

/// The player's clock speed (`time-speed`): how many times its own pace the
/// world clock runs, set on the pause panel. One by default and not saved,
/// so a world always opens at its own pace.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct TimeSpeed(pub f32);

impl Default for TimeSpeed {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The pause panel's speeds (`time-speed` design 1).
pub const TIME_SPEEDS: [u16; 4] = [1, 10, 60, 300];

/// How many times its own pace the clock runs, where something asks it to
/// run faster for a while: a showcase waiting on a crop or an egg, with a
/// caption saying so (`step-videos` design 7). Absent, the clock keeps its
/// own pace.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct ClockRate(pub f32);

/// MEASUREMENT (`baked-light-ease`): `PBD_CLOCK_RUNS=<rate>` keeps the clock
/// running in a capture or a run with `--time`, at `rate` times its own pace,
/// so a fixed-step capture can cross the sun's re-bakes and dusk. Unset, the
/// clock runs at its own pace where it runs at all.
pub fn clock_runs() -> Option<f32> {
    std::env::var("PBD_CLOCK_RUNS")
        .ok()
        .and_then(|rate| rate.trim().parse::<f32>().ok())
        .filter(|rate| rate.is_finite() && *rate > 0.0)
}

/// The radius the sky treats as solid ground: the water sheet, which sits
/// `depth_offset_m` below sea level. With the sea-level sphere instead, the
/// few pixels between the sheet's silhouette and that sphere's tangent drew
/// the sky shader's ground as a dark line along the sea horizon.
pub fn solid_radius(water: &WaterSettings) -> f32 {
    planet_radius() - water.depth_offset_m
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TimeSpeed>();
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
            .add_plugins(MaterialPlugin::<SunDiscMaterial>::default())
            .init_resource::<Sun>()
            .init_resource::<CloudNow>()
            .init_resource::<SkyLook>()
            .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
                CloudNow,
            >::default())
            .add_systems(Startup, (load_cloud_module, spawn_atmosphere))
            .add_systems(Update, (run_clock, follow_weather))
            .add_systems(
                PostUpdate,
                (position_atmosphere, follow_dome)
                    .chain()
                    .after(update_planet_frame)
                    .before(TransformSystems::Propagate)
                    .run_if(crate::world_open),
            );
    }
}

#[derive(Clone, Copy, ShaderType, Debug, PartialEq)]
pub struct SkyParameters {
    /// Planet center xyz, solid sea-level radius w, all in local world metres.
    pub center_radius: Vec4,
    /// Outer radius, normalized scale height, Rayleigh scale, Mie scale.
    pub atmosphere: Vec4,
    /// Unit vector toward sun xyz, radiance scale w.
    pub sun: Vec4,
    /// Rayleigh wavelength ratios RGB and Mie anisotropy w.
    pub scatter: Vec4,
    /// A lit city's glow in its air at night, RGB (`intro-cutscene` design
    /// 52; zero on every world without one); w spare.
    pub city: Vec4,
}

/// The cloud layer as the shaders' `pbd::clouds::CloudLayer` reads it, this
/// frame: its five lanes, built from `weather.ron` and the weather, extracted
/// for the clouds pass. One writer (`follow_weather`).
#[derive(
    Resource, Clone, Copy, Debug, Default, bevy::render::extract_resource::ExtractResource,
)]
pub struct CloudNow {
    pub clouds: Vec4,
    pub slab: Vec4,
    pub storm: Vec4,
    pub flash: Vec4,
    pub light: Vec4,
    pub shape: Vec4,
    pub cells: Vec4,
}

impl CloudNow {
    /// The lanes, in the order `pbd::clouds::CloudLayer` declares them.
    pub fn of(settings: &WeatherSettings, weather: &crate::weather::Weather, seconds: f32) -> Self {
        Self {
            clouds: Vec4::new(
                cloud_radius(),
                settings.cloud_ambient_sky,
                settings.cloud_extinction,
                settings.cloud_night_floor,
            ),
            slab: Vec4::new(
                CLOUD_THICKNESS,
                settings.cloud_ambient_ground,
                seconds,
                settings.cloud_phase_forward,
            ),
            storm: Vec4::new(
                settings.cloud_phase_back,
                settings.cloud_phase_blend,
                settings.cloud_storm_extinction,
                settings.lightning_cloud,
            ),
            flash: weather.flash,
            light: Vec4::new(
                settings.cloud_sun,
                settings.cloud_scatter_extinction_falloff,
                settings.cloud_scatter_energy_falloff,
                settings.cloud_scatter_phase_falloff,
            ),
            shape: Vec4::new(
                settings.cloud_deck_floor,
                settings.cloud_erosion,
                settings.cloud_shear,
                settings.cloud_shear_mps,
            ),
            cells: Vec4::new(
                settings.cloud_cells,
                settings.cloud_step_m,
                settings.cloud_max_steps as f32,
                // The sea's radius, which a cloud's sun is lifted from
                // (`dusk-clouds`).
                planet_radius(),
            ),
        }
    }
}

/// `shaders/clouds.wgsl` is imported (`#import pbd::clouds`) rather than drawn,
/// so nothing loads it unless this does; held for the app's life so the import
/// always resolves.
#[derive(Resource)]
struct CloudModule(#[allow(dead_code)] Handle<Shader>);

fn load_cloud_module(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(CloudModule(assets.load("shaders/clouds.wgsl")));
}

/// The dome's clear-sky Rayleigh scale, Mie scale and sun radiance: what the
/// overcast takes its fractions of. Written once, so the spawn and the per-frame
/// overcast cannot disagree about what a clear sky is.
const CLEAR_RAYLEIGH: f32 = 0.30;
const CLEAR_MIE: f32 = 0.018;
const CLEAR_SUN: f32 = 3.2;

/// The dome's Rayleigh scale, Mie scale and sun radiance under `cover`, as
/// Tenebris's renderer modulates them: the blue cut, the white haze lifted, the
/// whole dimmed. Pure so a test can hold full cover to the configured factors.
pub fn overcast_scatter(settings: &WeatherSettings, cover: f32) -> (f32, f32, f32) {
    let cover = cover.clamp(0.0, 1.0);
    (
        CLEAR_RAYLEIGH * (1.0 - cover * settings.overcast_sky_blue_cut),
        CLEAR_MIE * (1.0 + cover * settings.overcast_sky_haze),
        CLEAR_SUN * (1.0 - cover * settings.overcast_sky_dim),
    )
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub parameters: SkyParameters,
}

#[derive(Component)]
struct PlanetAtmosphere;

fn position_atmosphere(
    frame: Res<PlanetRenderFrame>,
    water: Res<WaterSettings>,
    time: Option<Res<Time>>,
    cameras: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    mut band: Local<HandoverBand>,
    mut shells: Query<(&mut Transform, &MeshMaterial3d<SkyMaterial>), With<PlanetAtmosphere>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
) {
    // The veil's hand-over climb (`intro-cutscene` design 58): at least a
    // second's worth of the eye's rate up or down.
    if let Some((camera, _)) = cameras.iter().find(|(_, c)| c.is_active) {
        let altitude =
            (camera.translation().as_dvec3() - frame.center).length() as f32 - planet_radius();
        if !handover_old() {
            band.step(altitude, time.as_ref().map_or(0.0, |t| t.delta_secs()));
        }
    }
    // This is already bounded by the f64 system-origin subtraction shared with
    // the terrain. Mesh positions and the shader's body centre must move as one.
    let center = frame.center.as_vec3();
    // The shell's mesh is made at Tenebris's size and scaled to the live
    // planet's (`intro-cutscene` 23x): exactly one on Tenebris.
    let scale = Vec3::splat(atmosphere_radius() / SHELL_MESH_RADIUS);
    let solid = solid_radius(&water);
    for (mut transform, material) in &mut shells {
        if transform.translation != center {
            transform.translation = center;
        }
        if transform.scale != scale {
            transform.scale = scale;
        }
        if materials.get(&material.0).is_some_and(|sky| {
            sky.parameters.center_radius != center.extend(solid)
                || sky.parameters.atmosphere.x != atmosphere_radius()
        }) && let Some(sky) = materials.get_mut(&material.0)
        {
            sky.parameters.center_radius = center.extend(solid);
            sky.parameters.atmosphere.x = atmosphere_radius();
        }
        if materials
            .get(&material.0)
            .is_some_and(|sky| sky.parameters.city.w != band.metres)
            && let Some(sky) = materials.get_mut(&material.0)
        {
            sky.parameters.city.w = band.metres;
        }
    }
}

/// How long the veil over the ground takes to come in or go out across the
/// shell's top at the least, s (`intro-cutscene` design 58).
pub const HANDOVER_S: f32 = 1.0;

/// The climb the veil's hand-over takes (`intro-cutscene` design 58): what
/// the eye covers in [`HANDOVER_S`] at its rate up or down, held while it is
/// crossing and let back down slowly, so it never shrinks under a fall.
#[derive(Default, Debug, Clone, Copy)]
pub struct HandoverBand {
    last: Option<f32>,
    pub metres: f32,
}

impl HandoverBand {
    pub fn step(&mut self, altitude_m: f32, dt: f32) {
        if !altitude_m.is_finite() {
            return;
        }
        let rate = match self.last {
            Some(last) if dt > 1e-4 => (altitude_m - last).abs() / dt,
            _ => 0.0,
        };
        self.last = Some(altitude_m);
        // A jump (a world's swap, a teleport) is not a rate.
        let rate = if rate > 20_000.0 { 0.0 } else { rate };
        let want = rate * HANDOVER_S;
        self.metres = if want > self.metres {
            want
        } else {
            self.metres + (want - self.metres) * (dt / 3.0).clamp(0.0, 1.0)
        };
    }
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky_atmosphere.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Front surfaces are used from orbit, back surfaces from the ground.
        // The fragment shader discards the other side to avoid double blending.
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = false;
            depth.depth_compare = CompareFunction::GreaterEqual;
        }
        Ok(())
    }
}

/// The sun seen from outside the atmosphere shell (`sun-in-space`).
///
/// The dome draws the sun as a term of its own shader, which from outside the
/// shell has fragments only where a ray meets the shell: a sun above the
/// shell's rim had no pixel, and one across it was cut flat along it. This is
/// `sky_atmosphere.wgsl` again, with `SUN_DISC` defined: a quad across the
/// sun's direction at 150 km, the same disc and glow, dimmed and reddened by
/// the air on its ray. From inside the shell it collapses to nothing and the
/// dome draws the sun as before. Its parameters are the dome's, copied each
/// frame by [`follow_dome`], so the two cannot disagree about the sun.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SunDiscMaterial {
    #[uniform(0)]
    pub parameters: SkyParameters,
}

/// The `SUN_DISC` quad's four corners, as two triangles.
const SUN_DISC_CORNERS: [[f32; 3]; 6] = [
    [-1.0, -1.0, 0.0],
    [1.0, -1.0, 0.0],
    [1.0, 1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
];

/// The sun's disc (hidden while the intro cutscene's camera is parked far
/// out, where it draws its own stars).
#[derive(Component)]
pub struct SunDisc;

impl Material for SunDiscMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/sky_atmosphere.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/sky_atmosphere.wgsl".into()
    }

    /// Light added over what the dome left: the shader writes alpha 0.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    /// The quad's entity stands at the planet's centre with the dome; one
    /// metre further in the back-to-front sort draws it just after the dome,
    /// so the dome's column is not laid over it a second time.
    fn depth_bias(&self) -> f32 {
        1.0
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        descriptor.vertex.shader_defs.push("SUN_DISC".into());
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("SUN_DISC".into());
        }
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = false;
            depth.depth_compare = CompareFunction::GreaterEqual;
        }
        Ok(())
    }
}

/// The sun quad follows the dome: the same parameters (the sun, the weather,
/// the planet's centre) and the same place in the sort. Written only when
/// they differ, so an unchanged frame uploads nothing.
#[allow(clippy::type_complexity)]
fn follow_dome(
    domes: Query<(&Transform, &MeshMaterial3d<SkyMaterial>), With<PlanetAtmosphere>>,
    mut discs: Query<
        (&mut Transform, &MeshMaterial3d<SunDiscMaterial>),
        (With<SunDisc>, Without<PlanetAtmosphere>),
    >,
    skies: Res<Assets<SkyMaterial>>,
    mut suns: ResMut<Assets<SunDiscMaterial>>,
) {
    let Some((dome_at, dome)) = domes.iter().next() else {
        return;
    };
    let Some(sky) = skies.get(&dome.0) else {
        return;
    };
    for (mut at, disc) in &mut discs {
        if at.translation != dome_at.translation {
            at.translation = dome_at.translation;
        }
        if suns
            .get(&disc.0)
            .is_some_and(|sun| sun.parameters != sky.parameters)
            && let Some(sun) = suns.get_mut(&disc.0)
        {
            sun.parameters = sky.parameters;
        }
    }
}

/// Hand the dome the cover overhead, and the clouds pass its lanes.
///
/// The dome's overcast greying reads the cover over the player, the same
/// number that decides whether it is raining on them. The clouds themselves
/// read the cover of every place they stand over, off the weather maps: a
/// cloud on the horizon is the atmosphere's cloud there, not the player's.
/// The air of the world being drawn (`intro-cutscene` design 23t, the first
/// step of `per-body-rendering`'s "per-body look is data"): Tenebris's
/// unless the intro cutscene visits another world, which sets it from
/// `world_looks.ron` with the generator.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SkyLook {
    /// Whether the world has air: an airless world draws no shell.
    pub air: bool,
    /// Rayleigh wavelength ratios RGB and Mie anisotropy w.
    pub scatter: Vec4,
    /// Multipliers on the clear Rayleigh and Mie scales.
    pub rayleigh: f32,
    pub mie: f32,
    /// The air shell's share of the radius over the ground
    /// ([`TENEBRIS_SHELL`] on Tenebris; less is thinner air).
    pub shell: f32,
    /// A multiplier on the weather's cloud cover and rain (1 on Tenebris;
    /// less is fewer clouds).
    pub cloud_cover: f32,
    /// A multiplier on the ground's and the sea's own distance haze (1 on
    /// Tenebris; `intro-cutscene` 23y round 3).
    pub haze: f32,
    /// An RGB multiplier on the sky's light, which fills the shade (ones on
    /// Tenebris).
    pub sky_light: Vec3,
    /// An RGB tint on the star's light on the ground (ones on Tenebris).
    pub sun: Vec3,
    /// A volumetric fog through the height fog when no rain drives it: x its
    /// extinction at the ground per metre, y its fall-off height m, and its
    /// colour (zeros on Tenebris: none).
    pub fog: Vec2,
    pub fog_color: Vec3,
    /// A lit city's glow at night in its air and under its clouds, RGB
    /// (`intro-cutscene` design 52; zeros on every world without one).
    pub city_air: Vec3,
}

/// The air of the world being drawn, as the render world's uniforms read it
/// ([`SkyLook::publish`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirNow {
    pub haze: f32,
    pub sky_light: Vec3,
    pub sun: Vec3,
    pub fog: Vec2,
    pub fog_color: Vec3,
    pub city_air: Vec3,
}

impl AirNow {
    /// Tenebris's air: every multiplier one, no fog.
    pub const TENEBRIS: Self = Self {
        haze: 1.0,
        sky_light: Vec3::ONE,
        sun: Vec3::ONE,
        fog: Vec2::ZERO,
        fog_color: Vec3::ZERO,
        city_air: Vec3::ZERO,
    };
}

static AIR_NOW: std::sync::RwLock<AirNow> = std::sync::RwLock::new(AirNow::TENEBRIS);

/// The air of the world being drawn.
pub fn air_now() -> AirNow {
    AIR_NOW.read().map_or(AirNow::TENEBRIS, |a| *a)
}

impl SkyLook {
    /// Make this the look the free functions and the weather's threads read
    /// ([`atmosphere_radius`], [`cloud_cover`], [`airless`]).
    pub fn publish(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        AIRLESS.store(!self.air, Relaxed);
        SHELL_BITS.store(self.shell.max(0.01).to_bits(), Relaxed);
        COVER_BITS.store(self.cloud_cover.clamp(0.0, 1.0).to_bits(), Relaxed);
        let now = AirNow {
            haze: self.haze,
            sky_light: self.sky_light,
            sun: self.sun,
            fog: self.fog,
            fog_color: self.fog_color,
            city_air: self.city_air,
        };
        if let Ok(mut air) = AIR_NOW.write()
            && *air != now
        {
            *air = now;
        }
    }
}

impl Default for SkyLook {
    fn default() -> Self {
        Self {
            air: true,
            scatter: TENEBRIS_SCATTER,
            rayleigh: 1.0,
            mie: 1.0,
            shell: TENEBRIS_SHELL,
            cloud_cover: 1.0,
            haze: 1.0,
            sky_light: Vec3::ONE,
            sun: Vec3::ONE,
            fog: Vec2::ZERO,
            fog_color: Vec3::ZERO,
            city_air: Vec3::ZERO,
        }
    }
}

/// Whether the world being drawn has no air ([`SkyLook::air`]), for the
/// render world's cloud puffs, which have no cloud to draw without it.
static AIRLESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the world being drawn has no air.
pub fn airless() -> bool {
    AIRLESS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Tenebris's Rayleigh wavelength ratios and Mie anisotropy.
pub const TENEBRIS_SCATTER: Vec4 = Vec4::new(0.16, 0.52, 1.30, 0.64);

#[allow(clippy::too_many_arguments)]
fn follow_weather(
    weather: Res<crate::weather::Weather>,
    settings: Res<WeatherSettings>,
    clock: Res<Time>,
    sun: Res<Sun>,
    look: Res<SkyLook>,
    mut shells: Query<
        (&MeshMaterial3d<SkyMaterial>, Option<&mut Visibility>),
        With<PlanetAtmosphere>,
    >,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut now: ResMut<CloudNow>,
) {
    *now = CloudNow::of(&settings, &weather, clock.elapsed_secs());
    look.publish();
    if !look.air {
        // no air, no cloud: nothing for the light to meet
        now.clouds.z = 0.0;
        now.storm.z = 0.0;
    }
    for (material, shown) in &mut shells {
        if let Some(mut shown) = shown {
            shown.set_if_neq(if look.air {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        if let Some(sky) = materials.get_mut(&material.0) {
            // The shell's sun rides the same clock everything else does; what
            // a moving sun changes is where the light comes FROM, and the
            // terminator the sky already draws turns that into a sunset.
            dome_air(
                &mut sky.parameters,
                &settings,
                weather.cover,
                &look,
                sun.direction(),
            );
        }
    }
}

/// The dome's air for a world in `look` under `cover` overhead, lit from
/// `sun` (a unit vector toward it): the overcast's greying of the clear
/// sky, the world's own scatter, Rayleigh and Mie, and the sun's way. The
/// live dome's, every frame, and a far world's (`intro-cutscene` design 40),
/// so the two cannot disagree. The centre and the radii are the caller's.
pub fn dome_air(
    sky: &mut SkyParameters,
    settings: &WeatherSettings,
    cover: f32,
    look: &SkyLook,
    sun: Vec3,
) {
    let (rayleigh, mie, radiance) = overcast_scatter(settings, cover);
    sky.atmosphere.z = rayleigh * look.rayleigh;
    sky.atmosphere.w = mie * look.mie;
    sky.scatter = look.scatter;
    sky.sun = sun.extend(radiance);
    sky.city = look.city_air.extend(sky.city.w);
}

/// The dome's normalized scale height (the air's density falls by e over
/// this share of the shell).
pub const DOME_SCALE_HEIGHT: f32 = 0.22;

/// The share of the live clouds held back, as bits: 0 shows all of them
/// (play), 1 none. The intro cutscene's hand-over from a far world's painted
/// clouds to the live ones (`intro-cutscene` design 40) runs it over a fixed
/// time; the clouds pass reads it from the render world.
static CLOUDS_HELD_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Show `shown` (0..1) of the live clouds.
pub fn set_clouds_shown(shown: f32) {
    let held = (1.0 - shown).clamp(0.0, 1.0);
    CLOUDS_HELD_BITS.store(held.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The share of the live clouds held back: 0 in play.
pub fn clouds_held() -> f32 {
    f32::from_bits(CLOUDS_HELD_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// Everything the weather decides about the dome: the overcast's greying and
/// dimming of the scattering and the sun by the cover overhead. One function
/// for the spawn and every frame after it.
fn apply_weather(
    sky: &mut SkyParameters,
    settings: &WeatherSettings,
    weather: &crate::weather::Weather,
) {
    let cover = weather.cover;
    // The same cover that dims the ground greys the dome, so the two cannot
    // disagree about the weather.
    let (rayleigh, mie, radiance) = overcast_scatter(settings, cover);
    sky.atmosphere.z = rayleigh;
    sky.atmosphere.w = mie;
    sky.sun.w = radiance;
}

#[allow(clippy::too_many_arguments)]
fn spawn_atmosphere(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut sun_discs: ResMut<Assets<SunDiscMaterial>>,
    water: Res<WaterSettings>,
    weather_settings: Res<WeatherSettings>,
    weather: Res<crate::weather::Weather>,
    sun: Res<Sun>,
) {
    // `PBD_NO_SKY` leaves the atmosphere shell unspawned so the clear colour
    // shows through. It is a hole DETECTOR rather than a look: against a flat
    // background, anything that is not terrain is a place the ground failed to
    // close, and no amount of squinting at a blue sky can tell those from the
    // sky over a ridge.
    if std::env::var("PBD_NO_SKY").is_ok() {
        return;
    }
    let sun = sun.direction();
    let mut parameters = SkyParameters {
        center_radius: Vec3::ZERO.extend(solid_radius(&water)),
        atmosphere: Vec4::new(
            atmosphere_radius(),
            DOME_SCALE_HEIGHT,
            CLEAR_RAYLEIGH,
            CLEAR_MIE,
        ),
        sun: sun.extend(CLEAR_SUN),
        scatter: TENEBRIS_SCATTER,
        city: Vec4::ZERO,
    };
    apply_weather(&mut parameters, &weather_settings, &weather);
    let material = materials.add(SkyMaterial { parameters });
    commands.spawn((
        Name::new("Planet atmosphere and cloud shell"),
        PlanetAtmosphere,
        Mesh3d(meshes.add(Sphere::new(SHELL_MESH_RADIUS).mesh().uv(96, 64))),
        MeshMaterial3d(material),
        Transform::IDENTITY,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    // The sun from outside the shell. Never culled and always visible, so
    // its pipeline is built while the loading screen is up, like the dome's;
    // from inside the shell its vertex shader collapses it.
    let quad = Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, SUN_DISC_CORNERS.to_vec());
    commands.spawn((
        Name::new("Sun disc seen from outside the shell"),
        SunDisc,
        Mesh3d(meshes.add(quad)),
        MeshMaterial3d(sun_discs.add(SunDiscMaterial { parameters })),
        Transform::IDENTITY,
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CelestialScene, PhysicsFrame};
    use bevy::math::DVec3;

    /// Tenebris's air is as it was (`intro-cutscene` 23y): the look's
    /// defaults and the statics' first values are its shell, 1.2 R exactly,
    /// and its whole cloud.
    #[test]
    fn tenebris_keeps_its_shell_and_its_cloud() {
        let look = SkyLook::default();
        assert_eq!((look.shell, look.cloud_cover), (TENEBRIS_SHELL, 1.0));
        assert_eq!(f32::from_bits(0x3e4c_cccd), TENEBRIS_SHELL);
        assert_eq!(f32::from_bits(0x3f80_0000), 1.0);
        assert_eq!(1.0 + TENEBRIS_SHELL, 1.2_f32);
    }

    /// There is one sun: nothing in the app names the core's fixed sun or
    /// keeps a constant of its own, so every consumer reads `Sun::direction`
    /// (`planet/light`, "No second copy of the sun").
    #[test]
    fn the_app_keeps_no_sun_of_its_own() {
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).expect("the source tree") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).expect("a source file");
                    // Split so this file's own needles do not match.
                    for needle in [["SUN_", "FIXED"], ["SUN_", "DIRECTION"]] {
                        if text.contains(&needle.concat()) {
                            found.push(format!("{} names {}", path.display(), needle.concat()));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.is_empty(), "{found:?}");
    }

    /// A capture pins the clock and it holds; a running clock moves with time.
    /// That is what makes a capture a function of its flags
    /// (`planet/light`, "A capture can stop the clock").
    #[test]
    fn a_pinned_clock_holds_and_a_running_one_moves() {
        use bevy::ecs::system::RunSystemOnce;
        for running in [false, true] {
            let mut world = World::new();
            let mut time = Time::<()>::default();
            time.advance_by(std::time::Duration::from_secs(30));
            world.insert_resource(time);
            let start = pbd_core::daylight::Clock::at(3, 12.0);
            world.insert_resource(Sun {
                clock: start,
                running,
            });
            world.run_system_once(run_clock).expect("the clock runs");
            let moved = world.resource::<Sun>().clock.seconds != start.seconds;
            assert_eq!(moved, running, "running: {running}");
        }
    }

    /// The light march and the view march take one extinction, the layer's,
    /// mixed by the cover: a numeric extinction in the light march is a cloud
    /// that shadows itself by a different rule than it hides the sky by, which
    /// is the `0.05` this replaced.
    #[test]
    fn the_cloud_light_march_uses_the_layers_extinction() {
        let shader = include_str!("../../../assets/shaders/clouds.wgsl");
        assert!(
            shader.contains(
                "let extinction = mix(layer.clouds.z, layer.storm.z, clamp(local.x, 0.0, 1.0));"
            ),
            "the view march's extinction is no longer the layer's"
        );
        let calls: Vec<&str> = shader
            .lines()
            .filter(|line| line.contains("cloud_light_depth(") && !line.contains("fn "))
            .collect();
        assert!(!calls.is_empty());
        for call in calls {
            assert!(
                call.contains(", extinction,"),
                "a light march takes an extinction other than the layer's: {call}"
            );
        }
        assert!(!shader.contains("*0.05"));
    }

    #[test]
    fn sky_shell_and_uniform_follow_the_same_f64_body_frame_as_terrain() {
        let body = DVec3::new(1e12, -2e12, 3e12);
        let mut scene = CelestialScene::planet_at_origin(planet_radius() as f64, 25.);
        scene.states[0].position = body;
        let mut app = App::new();
        app.insert_resource(scene)
            .insert_resource(PhysicsFrame(pbd_core::frame::LocalFrame {
                origin: body,
                ..default()
            }))
            .init_resource::<PlanetRenderFrame>()
            .insert_resource(WaterSettings::default())
            .init_resource::<Assets<SkyMaterial>>()
            .add_systems(
                PostUpdate,
                (update_planet_frame, position_atmosphere).chain(),
            );
        let material = app
            .world_mut()
            .resource_mut::<Assets<SkyMaterial>>()
            .add(SkyMaterial {
                parameters: SkyParameters {
                    center_radius: Vec3::ZERO.extend(solid_radius(&WaterSettings::default())),
                    atmosphere: Vec4::ZERO,
                    sun: Vec4::ZERO,
                    scatter: Vec4::ZERO,
                    city: Vec4::ZERO,
                },
            });
        let shell = app
            .world_mut()
            .spawn((
                PlanetAtmosphere,
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
            ))
            .id();

        for center in [Vec3::ZERO, Vec3::new(20_000.125, -40_000.25, 80_000.5)] {
            app.world_mut().resource_mut::<PhysicsFrame>().0.origin = body - center.as_dvec3();
            app.update();
            assert_eq!(
                app.world().resource::<PlanetRenderFrame>().center,
                center.as_dvec3()
            );
            assert_eq!(
                app.world().get::<Transform>(shell).unwrap().translation,
                center
            );
            let materials = app.world().resource::<Assets<SkyMaterial>>();
            assert_eq!(
                materials.get(&material).unwrap().parameters.center_radius,
                center.extend(solid_radius(&WaterSettings::default()))
            );
        }
    }

    #[test]
    fn full_cover_greys_and_dims_the_dome_by_the_configured_factors() {
        let s = WeatherSettings::default();
        assert_eq!(
            overcast_scatter(&s, 0.0),
            (CLEAR_RAYLEIGH, CLEAR_MIE, CLEAR_SUN)
        );
        let (rayleigh, mie, sun) = overcast_scatter(&s, 1.0);
        assert!((rayleigh - CLEAR_RAYLEIGH * (1.0 - s.overcast_sky_blue_cut)).abs() < 1e-6);
        assert!((mie - CLEAR_MIE * (1.0 + s.overcast_sky_haze)).abs() < 1e-6);
        assert!((sun - CLEAR_SUN * (1.0 - s.overcast_sky_dim)).abs() < 1e-6);
        // Cover outside the field's range is clamped, never extrapolated.
        assert_eq!(overcast_scatter(&s, 3.0), overcast_scatter(&s, 1.0));
    }
}

#[cfg(test)]
mod handover_tests {
    use super::*;

    /// `intro-cutscene` design 58: the veil's hand-over takes at least a
    /// second of the eye's climb or fall, and the owner's 200 m at rest; it
    /// never shrinks under a fall, and a jump is not a rate.
    #[test]
    fn the_veil_hands_over_in_time_not_in_one_frame() {
        let mut band = HandoverBand::default();
        band.step(5_000.0, 1.0 / 60.0);
        assert_eq!(band.metres, 0.0);
        // falling at 600 m/s
        let mut h = 5_000.0;
        for _ in 0..60 {
            h -= 10.0;
            band.step(h, 1.0 / 60.0);
        }
        assert!(
            (band.metres - 600.0 * HANDOVER_S).abs() < 1.0,
            "{}",
            band.metres
        );
        // a world's swap
        band.step(900_000.0, 1.0 / 60.0);
        assert!(band.metres > 500.0, "{}", band.metres);
        // at rest it eases back down
        for _ in 0..1200 {
            band.step(900_000.0, 1.0 / 60.0);
        }
        assert!(band.metres < 5.0, "{}", band.metres);
        let shader = include_str!("../../../assets/shaders/sky_atmosphere.wgsl");
        assert!(
            shader
                .contains("fn handover_m() -> f32 { return max(GROUND_HANDOVER_M, sky.city.w); }")
        );
        assert_eq!(shader.matches("smoothstep(0.0,handover_m(),").count(), 2);
    }
}

/// MEASUREMENT (`intro-cutscene` design 58): `PBD_HANDOVER_OLD=1` draws the
/// hand-overs as before: the cover under the camera over the whole frame
/// however high it is, the veil's 200 m over the shell at any speed, and
/// the far sphere lit by its star alone, so before and after can be shot
/// from one build.
pub fn handover_old() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PBD_HANDOVER_OLD").is_ok_and(|v| v.trim() == "1"))
}
