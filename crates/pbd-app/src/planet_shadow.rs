//! The sun's cascaded shadows (`sun-shadows`).
//!
//! Four depth maps, one layer of a texture array each, drawn from the sun
//! before the camera's pass: the planet's own records through its own
//! vertex shader and cull (decision 3), and each town's pieces from one
//! static buffer. The terrain reads them in its group 2 and what the field
//! lights reads them in its material (decision 4), both through
//! `sun_shadow.wgsl`, from one texture and one buffer of cascades.
//!
//! Where each cascade stands is `pbd_core::shadow`'s answer, fitted here in
//! the main world to the camera; which ones are redrawn this frame is its
//! schedule. The render world records the matrices each map was actually
//! drawn with, and those are what the receivers read, so a map not redrawn
//! and the matrices that read it never disagree.

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageCompareFunction, ImageFilterMode, ImageSamplerDescriptor,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d_array};
use bevy::render::storage::{GpuShaderStorageBuffer, ShaderStorageBuffer};
use pbd_core::shadow::{self as fit, CASCADES, Cascade, TEXELS};

/// The maps' depth format: 32-bit, so a box pulled kilometres toward a low
/// sun keeps millimetres of depth.
pub const SHADOW_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// How the cascades are drawn and read. Tuned against the captures in
/// `docs/screenshots/sun-shadows/`.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ShadowSettings {
    /// Off draws no maps and lights everything as if in the sun.
    pub enabled: bool,
    /// How far a receiver is lifted along its normal before it looks itself
    /// up, in texels of the cascade it reads: what keeps a lit face from
    /// shadowing itself (acne).
    pub normal_offset_texels: f32,
    /// How much nearer the sun a receiver counts itself, in texels.
    pub depth_bias_texels: f32,
    /// The share of a cascade's box, at its edge, across which it blends into
    /// the next.
    pub blend: f32,
}

/// The casters' slope-scaled depth bias, set in their pipelines: a caster
/// steep to the sun pushed back by twice its own slope across a texel.
const SLOPE_BIAS: f32 = 2.0;

impl Default for ShadowSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            normal_offset_texels: 1.5,
            depth_bias_texels: 1.0,
            blend: 0.1,
        }
    }
}

/// `SunCascades` in `sun_shadow.wgsl`: each cascade's matrix, its texel and
/// depth in metres, and the settings.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GpuCascades {
    pub clip_from_body: [[f32; 16]; CASCADES],
    pub texel_m: [f32; 4],
    pub depth_m: [f32; 4],
    pub settings: [f32; 4],
    /// `sun_shadow.wgsl`'s `quality`: the cascades drawn, the blur's two
    /// radii in texels, and the share of the map's side in use.
    pub quality: [f32; 4],
}

const CASCADES_BYTES: u64 = size_of::<GpuCascades>() as u64;

/// The maps and the buffer the receivers read, made once. Handles, so a
/// material can bind them as it binds a texture.
#[derive(Resource, Clone, ExtractResource)]
pub struct SunShadowMaps {
    pub map: Handle<Image>,
    pub cascades: Handle<ShaderStorageBuffer>,
}

/// This frame's cascades: where each stands as last drawn, and which are
/// redrawn now.
#[derive(Resource, Clone, Copy, Default, ExtractResource)]
pub struct SunCascades {
    pub drawn: fit::Drawn,
    /// The sun they were fitted to, for telling a jump in time from its drift.
    pub sun: Vec3,
    pub settings: Option<ShadowSettings>,
    /// The player's shadow quality they were fitted for.
    pub quality: crate::config::ShadowQuality,
}

/// Each town's pieces, as the triangles that cast, by site. A town adds
/// itself when it is spawned (`towns.rs`).
#[derive(Resource, Clone, Default, ExtractResource)]
pub struct TownCasters(pub Vec<(u32, Arc<TownCasting>)>);

/// How many cascades there are, for the towns' settings.
pub const CASCADE_COUNT: usize = CASCADES;

/// One town's casters (`crab-breeze-lessons` rank 5): its triangles in the
/// planet's frame, laid out chunk by chunk, each chunk with its bounds, so
/// a cascade draws only the chunks its box holds.
#[derive(Clone, Debug, Default)]
pub struct TownCasting {
    pub positions: Vec<[f32; 3]>,
    pub chunks: Vec<CasterChunk>,
}

/// A run of a town's caster triangles standing together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CasterChunk {
    /// Its bounds in the planet's frame.
    pub low: Vec3,
    pub high: Vec3,
    /// Its vertices in [`TownCasting::positions`].
    pub first: u32,
    pub count: u32,
    /// How many cascades it casts into, finest first: all of them, or fewer
    /// for a town's dressing.
    pub cascades: u8,
}

impl CasterChunk {
    /// Whether any of it can be drawn into a cascade's box: some corner's
    /// clip position on the inner side of every face of the box. A chunk
    /// wholly past one face is clipped whole by the rasterizer, so leaving
    /// it out draws the same map.
    pub fn in_box(&self, clip_from_body: &Mat4) -> bool {
        let corners = (0..8).map(|i| {
            let at = Vec3::new(
                if i & 1 == 0 { self.low.x } else { self.high.x },
                if i & 2 == 0 { self.low.y } else { self.high.y },
                if i & 4 == 0 { self.low.z } else { self.high.z },
            );
            *clip_from_body * at.extend(1.0)
        });
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for c in corners {
            let c = c.truncate() / c.w;
            low = low.min(c);
            high = high.max(c);
        }
        // A little slack, so a chunk on a face is never left out.
        const SLACK: f32 = 1e-3;
        high.x >= -1.0 - SLACK
            && low.x <= 1.0 + SLACK
            && high.y >= -1.0 - SLACK
            && low.y <= 1.0 + SLACK
            && high.z >= -SLACK
            && low.z <= 1.0 + SLACK
    }
}

/// Make the maps and the cascades' buffer.
fn create_maps(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut buffers: ResMut<Assets<ShaderStorageBuffer>>,
) {
    let mut map = Image::new_uninit(
        Extent3d {
            width: TEXELS,
            height: TEXELS,
            depth_or_array_layers: CASCADES as u32,
        },
        TextureDimension::D2,
        SHADOW_FORMAT,
        RenderAssetUsages::RENDER_WORLD,
    );
    map.texture_descriptor.label = Some("sun cascades");
    map.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    map.texture_view_descriptor = Some(TextureViewDescriptor {
        label: Some("sun cascades"),
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    // A linear comparison: each tap is a bilinear 2 x 2 of lit and shadowed.
    map.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("sun cascades".into()),
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Nearest,
        compare: Some(ImageCompareFunction::LessEqual),
        ..default()
    });
    let mut cascades = ShaderStorageBuffer::new(
        bytemuck::bytes_of(&GpuCascades::default()),
        RenderAssetUsages::RENDER_WORLD,
    );
    cascades.buffer_description.usage |= BufferUsages::COPY_DST;
    commands.insert_resource(SunShadowMaps {
        map: images.add(map),
        cascades: buffers.add(cascades),
    });
}

/// How far the sun may move between two frames before the cascades count it a
/// jump in time and redraw all four: a third of a degree, a few seconds of
/// the day at its own pace and one frame of the slider's.
const JUMP_COS: f32 = 0.999_983;

/// Fit the cascades to the camera, after it has moved.
pub(crate) fn fit_cascades(
    cameras: Query<(&Camera, &GlobalTransform, &Projection), With<Camera3d>>,
    frame: Option<Res<PlanetRenderFrame>>,
    sun: Option<Res<crate::sky::Sun>>,
    settings: Res<ShadowSettings>,
    quality: Option<Res<crate::config::SunShadowQuality>>,
    mut cascades: ResMut<SunCascades>,
    moonlight: Option<Res<crate::moonlight::Moonlight>>,
) {
    let quality = quality.map(|q| q.0).unwrap_or_default();
    let (Some(frame), Some(sun)) = (frame, sun) else {
        return;
    };
    let Some((transform, projection)) = cameras
        .iter()
        .find(|(camera, ..)| camera.is_active)
        .map(|(_, t, p)| (t, p))
    else {
        return;
    };
    let Projection::Perspective(lens) = projection else {
        return;
    };
    // One caster at a time (`moonlight` design 4): the sun, or at night the
    // brighter moon over the eye's horizon.
    let toward = moonlight.map_or(sun.direction(), |m| m.shadow_toward(sun.direction()));
    let view = fit::View {
        eye: transform.translation().as_dvec3() - frame.center,
        forward: transform.forward().as_dvec3(),
        up: transform.up().as_dvec3(),
        fov_y: f64::from(lens.fov),
        aspect: f64::from(lens.aspect_ratio),
    };
    // A new quality redraws every cascade at once, as a jump in time does.
    let jumped = cascades.sun.dot(toward) < JUMP_COS || cascades.quality != quality;
    let fitted = fit::fit_for(
        &view,
        toward.as_dvec3(),
        f64::from(planet_radius()),
        quality.cascades(),
        quality.texels(),
        reach_override().unwrap_or(quality.reach_m()),
    );
    cascades.quality = quality;
    cascades
        .drawn
        .update_for(fitted, jumped, quality.cascades());
    cascades.sun = toward;
    cascades.settings = Some(*settings);
}

/// The shadow pass's plugin: the maps, the fit, and the render world's
/// pipelines, bindings and draws (the draws run in `PlanetComputeNode`).
pub struct SunShadowPlugin;

impl Plugin for SunShadowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShadowSettings>()
            .init_resource::<crate::config::SunShadowQuality>()
            .init_resource::<SunCascades>()
            .init_resource::<TownCasters>()
            .add_plugins((
                ExtractResourcePlugin::<SunShadowMaps>::default(),
                ExtractResourcePlugin::<SunCascades>::default(),
                ExtractResourcePlugin::<TownCasters>::default(),
            ))
            .add_systems(Startup, (create_maps, load_module))
            .add_plugins(crate::moonlight::MoonlightPlugin)
            .add_systems(
                PostUpdate,
                fit_cascades
                    .after(TransformSystems::Propagate)
                    .run_if(crate::world_open),
            );
        let render_app = app.sub_app_mut(RenderApp);
        render_app
            .init_resource::<ShadowState>()
            .add_systems(
                RenderStartup,
                initialize_shadow_pipelines.after(super::initialize_pipelines),
            )
            .add_systems(
                Render,
                prepare_shadows
                    .in_set(RenderSystems::PrepareBindGroups)
                    .after(super::prepare_views),
            );
    }
}

/// `shaders/sun_shadow.wgsl` is imported (`#import pbd::sun_shadow`), never
/// drawn, so nothing loads it unless this does.
#[derive(Resource)]
struct ShadowModule(#[allow(dead_code)] Handle<Shader>);

fn load_module(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(ShadowModule(assets.load("shaders/sun_shadow.wgsl")));
}

/// The terrain's group 2: the maps, their comparison sampler and the
/// cascades.
pub(super) fn receiver_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "planet sun shadows",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d_array(TextureSampleType::Depth),
                sampler(SamplerBindingType::Comparison),
                storage_buffer_read_only_sized(false, NonZeroU64::new(CASCADES_BYTES)),
            ),
        ),
    )
}

fn caster_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "town caster",
        &BindGroupLayoutEntries::single(ShaderStages::VERTEX, uniform_buffer::<Mat4>(false)),
    )
}

#[derive(Resource)]
pub(super) struct ShadowPipelines {
    planet: CachedRenderPipelineId,
    town: CachedRenderPipelineId,
    caster_layout: BindGroupLayoutDescriptor,
    receiver_layout: BindGroupLayoutDescriptor,
}

fn depth_state() -> DepthStencilState {
    DepthStencilState {
        format: SHADOW_FORMAT,
        depth_write_enabled: true,
        depth_compare: CompareFunction::LessEqual,
        stencil: default(),
        bias: DepthBiasState {
            constant: 0,
            slope_scale: SLOPE_BIAS,
            clamp: 0.0,
        },
    }
}

fn initialize_shadow_pipelines(
    mut commands: Commands,
    assets: Res<AssetServer>,
    cache: Res<PipelineCache>,
    planet: Res<PlanetPipeline>,
) {
    let caster_layout = caster_layout();
    // Both faces cast: a blade wound toward the camera and a wall seen from
    // behind are casters all the same.
    let primitive = PrimitiveState {
        cull_mode: None,
        ..default()
    };
    let planet_id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some(Cow::Borrowed("sun cascade: planet")),
        layout: vec![planet.draw_layout.clone()],
        // `gpu-cuts` 2: the terrain's vertex shader without its light reads.
        vertex: VertexState {
            shader: planet.shader.clone(),
            entry_point: Some(Cow::Borrowed("vertex")),
            shader_defs: vec!["SHADOW_CASTER".into()],
            ..default()
        },
        fragment: Some(FragmentState {
            shader: planet.shader.clone(),
            entry_point: Some(Cow::Borrowed("shadow_fragment")),
            // A pricing instrument (`memory-leak` cut 8): it leaves parts of
            // the cut-out test out of the casters' fragment, so a
            // sitting can split the pass's cost between the test and the
            // raster. It changes the shadows; never for play.
            // `PBD_SHADOW_PRICE=flat,no_leaf,no_part` leaves the whole test,
            // the leaves' mask, or the levels' dither out.
            shader_defs: std::iter::once("SHADOW_CASTER".to_string())
                .chain(
                    std::env::var("PBD_SHADOW_PRICE")
                        .unwrap_or_default()
                        .split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .map(|p| format!("SHADOW_{}", p.to_uppercase())),
                )
                .map(Into::into)
                .collect(),
            targets: vec![],
        }),
        primitive,
        depth_stencil: Some(depth_state()),
        ..default()
    });
    let town_shader = assets.load("shaders/shadow_caster.wgsl");
    let town_id = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some(Cow::Borrowed("sun cascade: towns")),
        layout: vec![caster_layout.clone()],
        vertex: VertexState {
            shader: town_shader,
            entry_point: Some(Cow::Borrowed("vertex")),
            buffers: vec![bevy::mesh::VertexBufferLayout {
                array_stride: 12,
                step_mode: VertexStepMode::Vertex,
                attributes: vec![VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                }],
            }],
            ..default()
        },
        fragment: None,
        primitive,
        depth_stencil: Some(depth_state()),
        ..default()
    });
    commands.insert_resource(ShadowPipelines {
        planet: planet_id,
        town: town_id,
        caster_layout,
        receiver_layout: receiver_layout(),
    });
}

/// A town's triangles on the GPU.
struct TownBuffer {
    site: u32,
    source: Arc<TownCasting>,
    buffer: Buffer,
}

/// What the render world keeps between frames: the matrices each map was
/// last drawn with, the maps' layer views, the towns' buffers, and the
/// receivers' bind group.
#[derive(Resource, Default)]
pub(super) struct ShadowState {
    drawn: [Option<Cascade>; CASCADES],
    /// A cascade fitted but left undrawn because nothing in it could be
    /// shaded ([`shades_nothing`]): drawn the first frame it can again.
    stale: [bool; CASCADES],
    layers: Vec<TextureView>,
    texture: Option<TextureId>,
    /// The quality the maps were last drawn at.
    quality: Option<crate::config::ShadowQuality>,
    towns: Vec<TownBuffer>,
    pub(super) receiver: Option<BindGroup>,
}

/// One view's cascades: a uniform, a cull and three draws per cascade, and
/// one set of lists they take turns with, since each cascade's cull runs
/// just before its own draw.
#[derive(Component)]
pub(super) struct PlanetShadowGpu {
    uniforms: Vec<UniformBuffer<PlanetParams>>,
    _lists: Vec<Buffer>,
    indirect: Buffer,
    compute: Vec<BindGroup>,
    terrain: Vec<BindGroup>,
    foliage: Vec<BindGroup>,
    near: Vec<BindGroup>,
    column: Vec<BindGroup>,
    casters: Vec<(UniformBuffer<Mat4>, BindGroup)>,
    /// Which cascades are drawn this frame.
    draw: [bool; CASCADES],
}

#[allow(clippy::too_many_arguments)]
fn prepare_shadows(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    pipelines: Option<Res<ShadowPipelines>>,
    planet_pipeline: Option<Res<PlanetPipeline>>,
    planet: Option<Res<PlanetGpu>>,
    art: Option<Res<PlanetArt>>,
    images: Res<RenderAssets<GpuImage>>,
    storage: Res<RenderAssets<GpuShaderStorageBuffer>>,
    maps: Option<Res<SunShadowMaps>>,
    cascades: Option<Res<SunCascades>>,
    casters: Option<Res<TownCasters>>,
    mut state: ResMut<ShadowState>,
    mut views: Query<(Entity, &PlanetViewGpu, Option<&mut PlanetShadowGpu>)>,
) {
    let (Some(pipelines), Some(maps), Some(planet), Some(planet_pipeline), Some(art)) =
        (pipelines, maps, planet, planet_pipeline, art)
    else {
        return;
    };
    let cascades = cascades.map(|c| *c).unwrap_or_default();
    let casters = casters.map(|c| c.clone()).unwrap_or_default();
    let (Some(map), Some(buffer), Some(atlas)) = (
        images.get(&maps.map),
        storage.get(&maps.cascades),
        images.get(&art.0),
    ) else {
        return;
    };
    // The maps' layers, and the receivers' bind group, once per texture.
    if state.texture != Some(map.texture.id()) {
        state.layers = (0..CASCADES as u32)
            .map(|layer| {
                map.texture.create_view(&TextureViewDescriptor {
                    label: Some("sun cascade layer"),
                    dimension: Some(TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..default()
                })
            })
            .collect();
        state.receiver = Some(device.create_bind_group(
            Some("planet sun shadows"),
            &cache.get_bind_group_layout(&pipelines.receiver_layout),
            &BindGroupEntries::sequential((
                &map.texture_view,
                &map.sampler,
                buffer.buffer.as_entire_binding(),
            )),
        ));
        state.texture = Some(map.texture.id());
    }
    // The towns' triangles, uploaded once a town.
    state.towns.retain(|t| {
        casters
            .0
            .iter()
            .any(|(site, source)| *site == t.site && Arc::ptr_eq(source, &t.source))
    });
    for (site, source) in &casters.0 {
        if state.towns.iter().any(|t| t.site == *site) || source.positions.is_empty() {
            continue;
        }
        state.towns.push(TownBuffer {
            site: *site,
            source: source.clone(),
            buffer: device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("town caster"),
                contents: bytemuck::cast_slice(source.positions.as_slice()),
                usage: BufferUsages::VERTEX,
            }),
        });
    }
    let settings = cascades.settings.unwrap_or_default();
    let ready = cache.get_render_pipeline(pipelines.planet).is_some()
        && cache.get_render_pipeline(pipelines.town).is_some();
    let fitted = cascades
        .drawn
        .cascades
        .filter(|_| settings.enabled && ready);
    let quality = cascades.quality;
    let count = quality.cascades();
    if state.quality != Some(quality) {
        state.drawn = [None; CASCADES];
        state.quality = Some(quality);
    }
    let mut draw = [false; CASCADES];
    if let Some(fitted) = fitted {
        for i in 0..count {
            // A map never drawn is drawn now, whatever the schedule.
            let due = cascades.drawn.redraw[i] || state.drawn[i].is_none() || state.stale[i];
            if due {
                state.drawn[i] = Some(fitted[i]);
            }
            // A cascade with nothing to shade is fitted but not drawn
            // (`intro-cutscene` design 23h): its map would be read by nothing.
            let idle = shades_nothing(&fitted[i], cascades.sun.as_dvec3());
            draw[i] = due && !idle;
            state.stale[i] = due && idle;
        }
    }
    // What the receivers read: the matrices each map was drawn with, and no
    // shadow at all until every map has been drawn once.
    let mut gpu = GpuCascades::default();
    let whole = settings.enabled && state.drawn[..count].iter().all(Option::is_some);
    for (i, drawn) in state.drawn.iter().enumerate() {
        if let Some(c) = drawn {
            gpu.clip_from_body[i] = c.clip_from_body.as_mat4().to_cols_array();
            gpu.texel_m[i] = c.texel_m as f32;
            gpu.depth_m[i] = c.depth_m as f32;
        }
    }
    let (soft_least, spacing) = quality.blur_texels();
    gpu.quality = [
        count as f32,
        soft_least,
        spacing,
        quality.texels() as f32 / TEXELS as f32,
    ];
    gpu.settings = [
        if whole { 1.0 } else { 0.0 },
        settings.normal_offset_texels,
        settings.depth_bias_texels,
        settings.blend,
    ];
    queue.write_buffer(&buffer.buffer, 0, bytemuck::bytes_of(&gpu));

    for (entity, view, existing) in &mut views {
        let camera = view.uniform.get().clone();
        let params_for = |i: usize| {
            let mut p = camera.clone();
            if let Some(c) = &state.drawn[i] {
                p.clip_from_body = c.clip_from_body.as_mat4();
            }
            p.fade.w = 1.0;
            p
        };
        if let Some(mut gpu) = existing {
            for (i, _) in draw.iter().enumerate().filter(|(_, d)| **d) {
                gpu.uniforms[i].set(params_for(i));
                gpu.uniforms[i].write_buffer(&device, &queue);
                gpu.casters[i]
                    .0
                    .set(state.drawn[i].unwrap().clip_from_body.as_mat4());
                gpu.casters[i].0.write_buffer(&device, &queue);
            }
            gpu.draw = draw;
            continue;
        }
        let list = |label: &'static str, bytes: u64| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: bytes.max(4),
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let slots = u64::from(planet.slots);
        let visible = list("sun cascade terrain IDs", slots * 8);
        let foliage = list("sun cascade tree IDs", slots * 8);
        let column = list("sun cascade column IDs", slots * 4);
        // The sea and the clutter are not listed for a cascade; the cull
        // still binds somewhere for them.
        let water = list("sun cascade (no sea)", 4);
        let clutter = list("sun cascade (no clutter)", 4);
        // Nor the far forest's billboards (`intro-cutscene` design 41).
        let far = list("sun cascade (no far forest)", 4);
        let indirect = device.create_buffer(&BufferDescriptor {
            label: Some("sun cascade indirect draws"),
            size: INDIRECT_BYTES,
            usage: BufferUsages::STORAGE | BufferUsages::INDIRECT | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &indirect,
            super::NEAR_ARGS_OFFSET,
            bytemuck::cast_slice(&super::near_args()),
        );
        // The near trees cast their own shadow (`flora-v2` design 10.5).
        let near = list("sun cascade near tree IDs", super::NEAR_LIST_BYTES);
        let mut uniforms = Vec::new();
        let (mut compute, mut terrain, mut trees, mut columns, mut town) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut near_trees = Vec::new();
        for i in 0..CASCADES {
            let mut uniform = UniformBuffer::from(params_for(i));
            uniform.write_buffer(&device, &queue);
            let draw_group = |label: &'static str, list: &Buffer| {
                device.create_bind_group(
                    Some(label),
                    &cache.get_bind_group_layout(&planet_pipeline.draw_layout),
                    &BindGroupEntries::sequential((
                        &uniform,
                        planet.cells.as_entire_binding(),
                        list.as_entire_binding(),
                        &atlas.texture_view,
                        planet.columns.as_entire_binding(),
                        planet.light.as_entire_binding(),
                        planet.materials.as_entire_binding(),
                        planet.centres.as_entire_binding(),
                        planet.bounce.as_entire_binding(),
                        planet.lamp_bake.as_entire_binding(),
                        &planet.ssr_view,
                        planet.tree_kit.as_entire_binding(),
                    )),
                )
            };
            terrain.push(draw_group("sun cascade terrain", &visible));
            trees.push(draw_group("sun cascade trees", &foliage));
            near_trees.push(draw_group("sun cascade near trees", &near));
            columns.push(draw_group("sun cascade columns", &column));
            compute.push(device.create_bind_group(
                Some("sun cascade cull"),
                &cache.get_bind_group_layout(&planet_pipeline.compute_layout),
                &BindGroupEntries::sequential((
                    &uniform,
                    planet.cells.as_entire_binding(),
                    visible.as_entire_binding(),
                    indirect.as_entire_binding(),
                    foliage.as_entire_binding(),
                    water.as_entire_binding(),
                    clutter.as_entire_binding(),
                    column.as_entire_binding(),
                    near.as_entire_binding(),
                    far.as_entire_binding(),
                )),
            ));
            let mut caster = UniformBuffer::from(
                state.drawn[i].map_or(Mat4::IDENTITY, |c| c.clip_from_body.as_mat4()),
            );
            caster.write_buffer(&device, &queue);
            let group = device.create_bind_group(
                Some("town caster"),
                &cache.get_bind_group_layout(&pipelines.caster_layout),
                &BindGroupEntries::single(&caster),
            );
            town.push((caster, group));
            uniforms.push(uniform);
        }
        commands.entity(entity).insert(PlanetShadowGpu {
            uniforms,
            _lists: vec![visible, foliage, column, water, clutter, near, far],
            indirect,
            compute,
            terrain,
            foliage: trees,
            near: near_trees,
            column: columns,
            casters: town,
            draw,
        });
    }
}

/// The sun's elevation (its sine) under which a receiver takes no sun and
/// never reads the cascades: the shaders' `smoothstep(-0.0145, ...)`, with a
/// margin.
const NIGHT_ELEVATION: f64 = -0.025;

/// Whether a cascade has nothing to shade, so its map would be read by
/// nothing (`intro-cutscene` design 23h):
/// - its sphere lies wholly above the caster shell: every ground, tree and
///   town is under the shell, and the sphere bounds the slice of the view it
///   serves (the cutscene's climb, and any eye high over the ground);
/// - or the sun is below the horizon everywhere in it: the shaders read the
///   cascades only where the sun stands over the receiver's horizon (night).
fn shades_nothing(cascade: &Cascade, sun: DVec3) -> bool {
    let radius = f64::from(planet_radius());
    let height = cascade.centre.length();
    if height - cascade.radius > radius + pbd_core::shadow::CASTER_SHELL_M {
        return true;
    }
    // The widest any up in the sphere turns from the centre's, and the
    // highest the sun stands over any of them.
    if height <= cascade.radius || sun.length_squared() < 0.5 {
        return false;
    }
    let spread = (cascade.radius / height).asin();
    let from_up = sun.normalize().angle_between(cascade.centre / height);
    (from_up - spread).cos() < NIGHT_ELEVATION && from_up - spread > 0.0
}

/// A pricing instrument (`gpu-cuts`): `PBD_SHADOW_REACH=<metres>` replaces
/// the quality's shadow reach, so one build prices one reach against another.
fn reach_override() -> Option<f64> {
    static REACH: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *REACH.get_or_init(|| {
        std::env::var("PBD_SHADOW_REACH")
            .ok()
            .and_then(|v| v.parse().ok())
    })
}

/// A measurement instrument (`main-perf-2026-11`): `PBD_SHADOW_SKIP=terrain,
/// foliage,column,towns` leaves those casters out of every cascade, so a
/// sitting can price each part of the shadow pass on the same walk.
fn shadow_skip() -> &'static str {
    static SKIP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| std::env::var("PBD_SHADOW_SKIP").unwrap_or_default())
}

/// Draw this frame's cascades for one view: each one's cull, then its
/// terrain, trees, column tier and towns into its layer. Called from
/// `PlanetComputeNode` after the camera's own cull.
pub(super) fn draw_cascades(
    ctx: &mut RenderContext,
    world: &World,
    entity: Entity,
    clear: &ComputePipeline,
    compact: &ComputePipeline,
    slots: u32,
) {
    let (Some(gpu), Some(state), Some(pipelines)) = (
        world.get::<PlanetShadowGpu>(entity),
        world.get_resource::<ShadowState>(),
        world.get_resource::<ShadowPipelines>(),
    ) else {
        return;
    };
    if !gpu.draw.iter().any(|d| *d) || state.layers.len() != CASCADES {
        return;
    }
    let cache = world.resource::<PipelineCache>();
    let (Some(planet), Some(town)) = (
        cache.get_render_pipeline(pipelines.planet),
        cache.get_render_pipeline(pipelines.town),
    ) else {
        return;
    };
    let diagnostics = ctx.diagnostic_recorder();
    let span = diagnostics.time_span(ctx.command_encoder(), "planet_shadow");
    // Each cascade timed on its own (`play-frame-budget`), and its draw's
    // vertex and fragment invocations with it.
    const NAMES: [&str; CASCADES] = ["cascade_0", "cascade_1", "cascade_2", "cascade_3"];
    #[allow(clippy::needless_range_loop, reason = "i indexes five arrays")]
    for i in 0..CASCADES {
        if !gpu.draw[i] {
            continue;
        }
        let cascade_span = diagnostics.time_span(ctx.command_encoder(), NAMES[i]);
        {
            let mut pass = ctx
                .command_encoder()
                .begin_compute_pass(&ComputePassDescriptor {
                    label: Some("Cull hex columns for a sun cascade"),
                    ..default()
                });
            pass.set_bind_group(0, &*gpu.compute[i], &[]);
            pass.set_pipeline(clear);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(compact);
            pass.dispatch_workgroups(slots.div_ceil(128), 1, 1);
        }
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("sun cascade"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &state.layers[i],
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        // A lower quality draws into the corner of the map it uses.
        let side = state.quality.unwrap_or_default().texels() as f32;
        pass.set_viewport(0.0, 0.0, side, side, 0.0, 1.0);
        let draw_span = diagnostics.pass_span(&mut pass, "draw");
        let skip = shadow_skip();
        // Nearest the sun first (`memory-leak` cut 8): the towns, which
        // have no cut-outs, then the trees' crowns, then the ground under
        // them. A caster whose fragment can discard cannot be rejected by
        // depth it has not written yet, but it can by depth already there:
        // drawn after what stands over it, the ground and the lower crowns
        // are left unshaded where they are hidden. The nearest depth wins
        // each texel in any order, so the maps are the same.
        // `PBD_SHADOW_ORDER_OLD` draws the ground first, as before.
        let old_order = std::env::var_os("PBD_SHADOW_ORDER_OLD").is_some();
        let towns = |pass: &mut wgpu::RenderPass<'_>| {
            if skip.contains("towns") {
                return;
            }
            pass.set_pipeline(town);
            pass.set_bind_group(0, &*gpu.casters[i].1, &[]);
            // Only the chunks this cascade's box holds, and a town's dressing
            // only into the finer cascades (`crab-breeze-lessons` rank 5).
            let clip = state.drawn[i].map(|c| c.clip_from_body.as_mat4());
            for t in &state.towns {
                pass.set_vertex_buffer(0, (*t.buffer).slice(..));
                for chunk in &t.source.chunks {
                    if usize::from(chunk.cascades) <= i
                        || clip.is_some_and(|clip| !chunk.in_box(&clip))
                    {
                        continue;
                    }
                    pass.draw(chunk.first..chunk.first + chunk.count, 0..1);
                }
            }
        };
        let foliage = |pass: &mut wgpu::RenderPass<'_>| {
            if skip.contains("foliage") {
                return;
            }
            pass.set_bind_group(0, &*gpu.foliage[i], &[]);
            pass.draw_indirect(&gpu.indirect, 16);
            // The detailed near trees (`flora-v2` design 10) are foliage too.
            pass.set_bind_group(0, &*gpu.near[i], &[]);
            for s in 0..super::NEAR_SPECIES {
                pass.draw_indirect(&gpu.indirect, super::NEAR_ARGS_OFFSET + 16 * s);
            }
        };
        let ground = |pass: &mut wgpu::RenderPass<'_>| {
            if !skip.contains("terrain") {
                pass.set_bind_group(0, &*gpu.terrain[i], &[]);
                pass.draw_indirect(&gpu.indirect, 0);
            }
            if !skip.contains("column") {
                pass.set_bind_group(0, &*gpu.column[i], &[]);
                pass.draw_indirect(&gpu.indirect, 64);
            }
        };
        if old_order {
            pass.set_pipeline(planet);
            ground(&mut pass);
            foliage(&mut pass);
            towns(&mut pass);
        } else {
            towns(&mut pass);
            pass.set_pipeline(planet);
            foliage(&mut pass);
            ground(&mut pass);
        }
        draw_span.end(&mut pass);
        drop(pass);
        cascade_span.end(ctx.command_encoder());
    }
    span.end(ctx.command_encoder());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cascades' buffer is the struct `sun_shadow.wgsl` declares, as naga
    /// lays it out.
    #[test]
    fn the_cascades_buffer_is_the_shaders_struct() {
        let source = crate::shader_tests::sun_shadow_source();
        assert_eq!(
            CASCADES_BYTES as u32,
            crate::shader_tests::wgsl_struct_size("sun_shadow.wgsl", &source, "SunCascades")
        );
    }

    /// The pass is timed as a top-level span of its own, `planet_shadow`,
    /// which `--frame-log`'s GPU total sums with the others
    /// (`desktop::gpu_times`) and `tools/perf_suite.py` reports.
    #[test]
    fn the_shadow_pass_is_timed_as_its_own_span() {
        let source = include_str!("planet_shadow.rs");
        assert!(source.contains(&format!(
            "time_span(ctx.command_encoder(), \"{}\")",
            "planet_shadow"
        )));
    }

    /// A caster chunk is drawn into a cascade when any of it is in its box,
    /// and left out only when all of it is past one face
    /// (`crab-breeze-lessons` rank 5).
    #[test]
    fn a_cascade_high_over_the_ground_or_in_the_night_shades_nothing() {
        let at = |height: f64, sun: DVec3| {
            let eye = DVec3::Y * (f64::from(planet_radius()) + height);
            let view = fit::View {
                eye,
                forward: (DVec3::X - DVec3::Y).normalize(),
                up: (DVec3::X + DVec3::Y).normalize(),
                fov_y: 60f64.to_radians(),
                aspect: 1.6,
            };
            fit::fit_for(
                &view,
                sun,
                f64::from(planet_radius()),
                CASCADES,
                TEXELS,
                200.0,
            )
            .map(|c| shades_nothing(&c, sun))
        };
        let noon = DVec3::new(0.3, 1.0, 0.2).normalize();
        let dusk = DVec3::new(1.0, 0.01, 0.0).normalize();
        let night = DVec3::new(1.0, -0.4, 0.0).normalize();
        // walking by day or at dusk every cascade is drawn; 1.2 km up, none is
        assert_eq!(at(2.0, noon), [false; CASCADES]);
        assert_eq!(at(2.0, dusk), [false; CASCADES]);
        assert_eq!(at(1_200.0, noon), [true; CASCADES]);
        // at night none is drawn, the sun under every horizon in them
        assert_eq!(at(2.0, night), [true; CASCADES]);
    }

    #[test]
    fn a_caster_chunk_is_drawn_where_its_box_reaches() {
        // A cascade 20 m across and 100 m deep, looking down -z.
        let clip = Mat4::orthographic_rh(-10.0, 10.0, -10.0, 10.0, 0.0, 100.0);
        let chunk = |low: Vec3, high: Vec3| CasterChunk {
            low,
            high,
            first: 0,
            count: 3,
            cascades: 4,
        };
        assert!(chunk(Vec3::new(-1.0, -1.0, -5.0), Vec3::new(1.0, 1.0, -4.0)).in_box(&clip));
        // Straddling the edge: in.
        assert!(chunk(Vec3::new(9.0, -1.0, -5.0), Vec3::new(30.0, 1.0, -4.0)).in_box(&clip));
        // Wholly to the side, behind the near face or past the far one: out.
        assert!(!chunk(Vec3::new(11.0, -1.0, -5.0), Vec3::new(30.0, 1.0, -4.0)).in_box(&clip));
        assert!(!chunk(Vec3::new(-1.0, -1.0, 1.0), Vec3::new(1.0, 1.0, 5.0)).in_box(&clip));
        assert!(!chunk(Vec3::new(-1.0, -1.0, -300.0), Vec3::new(1.0, 1.0, -200.0)).in_box(&clip));
    }

    /// The town caster's shader parses and validates, and names the entry
    /// its pipeline asks for.
    #[test]
    fn the_caster_shader_compiles() {
        let source = include_str!("../../../assets/shaders/shadow_caster.wgsl");
        let module = naga::front::wgsl::parse_str(source).expect("shadow_caster.wgsl parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("shadow_caster.wgsl validates");
        assert!(module.entry_points.iter().any(|e| e.name == "vertex"));
    }
}
