//! A complete, closed hex/pentagon world drawn from persistent GPU topology.
//!
//! CPU columns are authoritative. A compute pass compacts visible column IDs
//! and writes an indirect draw; the vertex shader reconstructs caps, exposed
//! walls, and decorative trees. No expanded terrain vertex buffer is uploaded.
//! This is a surface-column prototype, not the editable volumetric chunk engine.

#[path = "planet_cloud_noise.rs"]
mod cloud_noise;
#[path = "planet_cloud_puffs.rs"]
mod cloud_puffs;
pub use cloud_puffs::sites_radius as cloud_puff_sites_radius;
#[path = "planet_cloud_timer.rs"]
mod cloud_timer;
pub use cloud_timer::cloud_gpu_ms;
#[path = "planet_bounce.rs"]
pub mod bounce;
#[path = "planet_column.rs"]
pub mod column;
pub use column::mouth_of;
#[path = "planet_contact.rs"]
mod contact;
#[path = "planet_handover.rs"]
pub mod handover;
#[path = "planet_lattice.rs"]
pub(crate) mod lattice;
#[path = "planet_lod.rs"]
pub(crate) mod lod;
#[path = "planet_reflect.rs"]
mod reflect;
#[path = "planet_shadow.rs"]
pub mod shadow;
#[path = "planet_splash.rs"]
pub mod splash;
#[path = "planet_ssr.rs"]
mod ssr;
#[path = "planet_terrain.rs"]
pub(crate) mod terrain;
#[path = "planet_tier_gpu.rs"]
pub(crate) mod tier_gpu;
#[path = "planet_topology.rs"]
pub(crate) mod topology;
#[path = "planet_trees.rs"]
pub(crate) mod trees;
/// The detailed trees' kit, for the far canopy's bake (`intro-cutscene` 58).
pub use trees::kit as tree_kit;
/// The tree kit's tiles, for the planted trees' draw (`regrow-everything` 4).
pub use trees::read_textures as tree_textures;
#[cfg(test)]
#[path = "planet_visibility_tests.rs"]
mod visibility_tests;
#[path = "planet_water.rs"]
mod water;
#[path = "planet_weather.rs"]
pub mod weather_maps;

pub use contact::{PlanetContact, SurfaceContact};
pub use lod::{
    Applied, DuskLamps, LodLookahead, LodRefresh, NearField, PlanetFine, band_m, base_level,
    cell_scale, finest_level, tile_width_m,
};
pub use terrain::{
    DIRT, ELEVATION_STEP, GRASS_SIDE, Pin, PinGuard, SNOW_SIDE, TENEBRIS_FINEST_LEVEL,
    TENEBRIS_RADIUS, TILESETS, WATER, generator_version, nearest_ground_near, planet_finest_level,
    planet_radius, river_channel, set_biome_sheets, sheet_index, snow_slot, surface_code,
    surface_height, switch_generator, terrain_config, terrain_epoch, terrain_radius, tileset_slot,
};
pub use water::{
    EyeWater, EyeWaterState, LensDrops, RainShadows, emerge, eye_surface_radius, eye_under_water,
    eye_water_at, inland_surface, submersion,
};

use bevy::math::{DMat4, DVec3};
use bevy::{
    core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT,
    image::{ImageLoaderSettings, ImageSampler},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        diagnostic::RecordDiagnostics,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_graph::{self, RenderGraph, RenderLabel},
        render_phase::TrackedRenderPass,
        render_resource::{
            binding_types::{
                storage_buffer_read_only_sized, storage_buffer_sized, texture_2d, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue},
        sync_world::SyncToRenderWorld,
        texture::GpuImage,
        view::{ExtractedView, ViewTarget},
    },
};
use bytemuck::{Pod, Zeroable};
use std::{borrow::Cow, num::NonZeroU64, sync::Arc};

// Trees live on the finest tier, so they reach exactly as far as it does.
// Above the band's radius plus the highest summit and a tree, no tree can be
// in range, and the foliage draw is disabled outright.
// Trees stand on every fine level out to the coarsest band's edge, fading
// out across its ring (`distance-lod-fade`).
fn foliage_draw_distance() -> f32 {
    lod::band_m()[0]
}
fn foliage_draw_cutoff_altitude() -> f32 {
    foliage_draw_distance() + 600.
}

/// Blades the clutter vertex budget covers. An indirect draw has ONE vertex
/// count for every instance, so this is the upper bound a cell can roll and
/// `ScatterSettings::validate` refuses a config that asks for more: a file that
/// said twenty and drew eighteen would be a disagreement nobody could see.
pub const GRASS_BLADE_BUDGET: u32 = 18;
/// Vertices per clutter instance, which is the whole of what one cell can grow:
/// the blades, then a flower, a pebble, a bush and a dead shrub. A piece a cell
/// did not roll collapses to a degenerate triangle, the way a tree part a cell
/// does not carry already does.
///
/// The shipping shader is the only consumer of these two, because an indirect
/// draw reads its vertex count out of the buffer the compute pass wrote. They
/// exist here so a test can hold that shader to the arithmetic, which is why
/// they are test-only: a second copy compiled into the binary and read by
/// nobody would be exactly the drift they are meant to catch.
#[cfg(test)]
pub(crate) fn clutter_vertices() -> u32 {
    // ...and `flora-v2`'s mushroom (a stem and a cap prism) and fern (four
    // fronds).
    GRASS_BLADE_BUDGET * 2 * 6 + 18 + 54 + 108 + 36 + 2 * 54 + 4 * 6
}
/// Vertices per tree in the impostor draw (`flora-v2` design 10.5,
/// `crossed-tree-cards`): four fixed crossed cards, of which the far ring
/// draws two, then the crown cap. The near model is drawn by the near draws
/// (`trees::near_vertices`).
#[cfg(test)]
pub(crate) fn foliage_vertices() -> u32 {
    4 * 6 + 6
}
/// Where the clutter branch starts in the shared vertex shader: after the
/// terrain's 60 and the foliage.
#[cfg(test)]
pub(crate) fn clutter_first_vertex() -> u32 {
    60 + foliage_vertices()
}
/// Bytes of indirect draw arguments the compute pass publishes: five draws of
/// four words each - terrain, foliage, water, clutter, the column tier. The
/// shader's `array<DrawArgs,5>` is the same number, and it is the binding's
/// minimum size, which is what a fifth draw added to only one of the two fails
/// on: a pipeline whose layout still says four is refused at creation with
/// "shader global binding 3 is not available", which names the binding and not
/// the draw that outgrew it.
///
/// Then nine more, the near trees, one per species (`flora-v2` design
/// 10.5), whose vertex counts and first vertices the CPU writes once when
/// the buffer is made (`near_args`) and the cull only counts instances into.
///
/// Then one more, the far forest's billboards (`intro-cutscene` design 41),
/// which the cull writes whole each frame.
pub(crate) const INDIRECT_BYTES: u64 = (5 + NEAR_SPECIES + 1) * 16;
/// Where the far forest's draw arguments are in the indirect buffer.
pub(crate) const FAR_ARGS_OFFSET: u64 = (5 + NEAR_SPECIES) * 16;
/// Entries the far forest's list holds (`intro-cutscene` design 41): a tree
/// a word, for every tree the coarser fine levels cover in view, both
/// partitions while a landing dissolves. Past it the cull lists no more and
/// the vertex shader draws nothing for the rest.
pub(crate) const FAR_TREE_CAP: u64 = 6 << 20;
/// The record index bits of a far tree's entry (`FAR_INDEX_MASK` in the
/// shaders): every slot of the records buffer must fit them.
pub(crate) const FAR_INDEX_BITS: u32 = 21;
/// The near draws: one per species, krummholz the ninth (`mountain-ground`).
pub(crate) const NEAR_SPECIES: u64 = pbd_core::tree_kit::SPECIES.len() as u64;
/// Where the near draws' arguments start in the indirect buffer.
pub(crate) const NEAR_ARGS_OFFSET: u64 = 5 * 16;

/// The near draws' arguments, as the indirect buffer holds them after the
/// first five: per species its vertex count, no instances yet, its first
/// vertex (the species over bit 16) and no first instance.
pub(crate) fn near_args() -> Vec<u32> {
    trees::near_vertices()
        .iter()
        .enumerate()
        .flat_map(|(s, n)| [*n, 0, trees::NEAR_FIRST_VERTEX + ((s as u32) << 16), 0])
        .collect()
}
/// Bytes of the near-tree list: a region of `NEAR_CAP` entries per species.
pub(crate) const NEAR_LIST_BYTES: u64 = NEAR_SPECIES * trees::NEAR_CAP as u64 * 4;

/// Vertices per column instance: a cave ceiling fan and a cave floor fan per
/// run, then one flank quad per side per run per stretch of the NEIGHBOUR's
/// air, since a column of `MAX_RUNS` runs has one more air gap than it has
/// runs. Same arrangement as the clutter budget above, and for the same reason.
#[cfg(test)]
pub(crate) fn column_vertices() -> u32 {
    let runs = pbd_core::column::MAX_RUNS as u32;
    // ...and a lamp: two boxes of 36 (a torch's body is an entity, `held::placed`).
    runs * (18 + 18) + 6 * runs * (runs + 1) * 6 + 72
}
/// Where the column branch starts: after the clutter.
#[cfg(test)]
pub(crate) fn column_first_vertex() -> u32 {
    clutter_first_vertex() + clutter_vertices()
}

/// The preview body's centre in the translating render/physics frame. System
/// positions are subtracted in f64 before any bounded GPU coordinate is cast.
#[derive(Resource, Clone, Copy, Default, ExtractResource)]
pub struct PlanetRenderFrame {
    /// The planet's centre in render space (`movement-smoothness` design 6):
    /// `-origin` in play.
    pub center: DVec3,
    /// The render origin, in physics space: render = physics - origin.
    pub origin: DVec3,
}

pub(crate) fn update_planet_frame(
    scene: Res<crate::CelestialScene>,
    frame: Res<crate::PhysicsFrame>,
    mut render_frame: ResMut<PlanetRenderFrame>,
) {
    if let Some(body) = scene.states.first() {
        render_frame.center = body.position - frame.0.origin - render_frame.origin;
    }
}

impl PlanetRenderFrame {
    /// The planet's centre in physics space (Avian's `Position`): 0 in play.
    /// A `Position` is planet-local as `position - physics_center()`, never
    /// `- center`, which is render space.
    pub fn physics_center(self) -> DVec3 {
        self.center + self.origin
    }

    fn camera_and_clip(
        self,
        world_from_view: &GlobalTransform,
        clip_from_view: Mat4,
        clip_from_world: Option<Mat4>,
    ) -> (Vec3, Mat4) {
        let camera = (world_from_view.translation().as_dvec3() - self.center).as_vec3();
        let clip_from_body = if let Some(clip) = clip_from_world {
            (clip.as_dmat4() * DMat4::from_translation(self.center)).as_mat4()
        } else {
            // Equivalent to clip_from_world * world_from_body, but invert the
            // bounded camera transform so large translations never enter f32
            // matrix multiplication before cancelling one another.
            let mut body_from_view = world_from_view.to_matrix();
            body_from_view.w_axis = camera.extend(1.);
            clip_from_view * body_from_view.inverse()
        };
        (camera, clip_from_body)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct GpuCell {
    pub direction_height: [f32; 4],
    // xyz is the shared corner ray; w is this edge's adjacent surface height,
    // negative under the sea.
    pub corners: [[f32; 4]; 6],
    // Degree in the low byte and level above it, explicit biome, baked sky
    // occlusion (0..65535), stable cell ID.
    pub metadata: [u32; 4],
    // The level below's cells this one belongs to: itself when centred on a
    // coarse vertex, the two whose edge it bisects otherwise. w carries the
    // fine floor of sides 0 and 1: the height at that edge's midpoint.
    pub owner_a: [f32; 4],
    pub owner_b: [f32; 4],
    // Fine floors of sides 2 to 5.
    pub floors: [f32; 4],
    // x: the tree this cell stands, the stable id of the finest cell at its
    // centre (`distance-lod-fade`): a coarse cell's tree is the fine tree
    // standing where it stood. An integer lane, never float bits, which a GPU
    // may flush as denormals. y: the cell's exact key (`pbd_core::cell_key`),
    // which an edit is saved and found by; `NO_KEY` on the base level. zw
    // spare.
    pub spare: [u32; 4],
}

/// The key lane of a record that has no key: a base-level cell, which no
/// edit is ever made on. Bit 31 is set, which no key has.
pub const NO_KEY: u32 = u32::MAX;

impl GpuCell {
    /// The cell's exact key (`pbd_core::cell_key`): what its edits are saved
    /// and found by. `metadata[3]` is the old hash, kept only as the seed the
    /// shaders roll clutter and texture from; it collides, so nothing is
    /// looked up by it.
    pub fn key(&self) -> u32 {
        self.spare[1]
    }

    pub fn degree(&self) -> usize {
        (self.metadata[0] & 0xff) as usize
    }
}

// Match the WGSL Cell storage ABI. These inspect the actual upload type; the
// standalone shader validator separately inspects the parsed shader layouts.
const _: [(); 192] = [(); size_of::<GpuCell>()];
const _: [(); 16] = [(); std::mem::offset_of!(GpuCell, corners)];
const _: [(); 112] = [(); std::mem::offset_of!(GpuCell, metadata)];
const _: [(); 128] = [(); std::mem::offset_of!(GpuCell, owner_a)];
const _: [(); 160] = [(); std::mem::offset_of!(GpuCell, floors)];

/// The base records, and which build of them: a switch of generator builds
/// new ones, and the render world rewrites its buffer when the generation
/// moves (`bigger-biomes` decision 8).
#[derive(Resource, Clone, ExtractResource)]
struct PlanetBase {
    cells: Arc<Vec<GpuCell>>,
    generation: u64,
}

#[derive(Resource, Clone, Default, ExtractResource)]
pub(crate) struct PlanetClock(f32);

/// The per-biome flora tables as the shaders read them (`flora-v2` design
/// 6): fern weight, mushroom weight, flower colour bits and deciduous per
/// biome; then the tuft ramps as `0xRRGGBB`, w one for red caps; then the
/// plants' tile means and, in w, the fruit the trees bear (design 9) in the
/// low half and the open world's tree table in the high half (design 12.1).
fn flora_tables() -> ([Vec4; 8], [UVec4; 8], [UVec4; 8]) {
    // The live world's roster (`intro-cutscene` 23y): Tenebris's tables on
    // every Tenebris version.
    let roster = terrain_config().flora.roster();
    let (biome_flora, tuft, means_of, fruit) = (
        roster.biome_flora,
        roster.tuft_ramps,
        roster.plant_means,
        roster.fruit,
    );
    let biome = biome_flora.map(|b| {
        Vec4::new(
            b.fern,
            b.mushroom,
            b.flowers as f32,
            if b.deciduous { 1.0 } else { 0.0 },
        )
    });
    let mut ramps = [UVec4::ZERO; 8];
    // w: 0 brown caps, 1 red with white flecks, 2 Sequoia's glowing pink.
    let pink = roster.caps == pbd_core::flora_kit::Caps::GlowingPink;
    for (i, ramp) in tuft.iter().enumerate() {
        let caps = if pink {
            2
        } else {
            biome_flora[i].red_caps as u32
        };
        ramps[i] = UVec4::new(ramp[0], ramp[1], ramp[2], caps);
    }
    let mut means = [UVec4::ZERO; 8];
    for (i, m) in means_of.iter().enumerate() {
        let trees = terrain_config().trees.packed(i);
        means[i] = UVec4::new(m[0], m[1], m[2], fruit[i] | trees);
    }
    (biome, ramps, means)
}

/// A world's tree mix per biome and its flora word as the shaders read
/// them (`tree_mix`, `flora_world`; `intro-cutscene` design 23y).
pub(crate) fn flora_world_tables(roster: &pbd_core::flora_kit::Roster) -> ([UVec4; 8], UVec4) {
    let mix = std::array::from_fn(|b| UVec4::from_array(roster.packed_mix(b)));
    let world = UVec4::new(
        roster.cactus_density,
        roster.krummholz.map_or(0xff, |s| s.index()),
        roster.reach_m.to_bits(),
        0,
    );
    (mix, world)
}

/// The far canopy's tables (`intro-cutscene` design 58): per biome its
/// crown colour and the cells a tree covers from above, and from the side
/// four biomes a lane; nought where a biome grows no tree.
pub(crate) fn canopy_tables() -> ([Vec4; 8], [Vec4; 2]) {
    let cfg = terrain_config();
    let w = cfg.cell_width_m();
    let cell_m2 = 0.5 * 3f32.sqrt() * w * w;
    let roster = cfg.flora.roster();
    let kit = trees::kit();
    let mut top = [Vec4::ZERO; 8];
    let mut side = [0.0f32; 8];
    for b in 0..8 {
        let density = cfg.trees.density[b] as f32;
        if let Some(c) = pbd_core::tree_kit::canopy(kit, roster, b, density, cell_m2) {
            top[b] = Vec4::new(c.colour[0], c.colour[1], c.colour[2], c.top_m2 / cell_m2);
            side[b] = c.side_m2 / cell_m2;
        }
    }
    static LOGGED: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);
    if let Ok(mut logged) = LOGGED.lock()
        && *logged != Some(terrain::generator_version())
    {
        *logged = Some(terrain::generator_version());
        info!(
            "CANOPY generator {}: per biome colour and cells from above, from the side {:?} {:?}",
            terrain::generator_version(),
            top.map(|v| v.to_array().map(|x| (x * 1000.0).round() / 1000.0)),
            side.map(|x| (x * 100.0).round() / 100.0)
        );
    }
    (
        top,
        [
            Vec4::new(side[0], side[1], side[2], side[3]),
            Vec4::new(side[4], side[5], side[6], side[7]),
        ],
    )
}

/// MEASUREMENT (`intro-cutscene` design 58): `PBD_CANOPY_OFF=1` draws as
/// before the far canopy: no canopy on the ground or the far sphere, and the
/// trees' reach coming on at once, so the change can be shot before and
/// after from one build.
pub fn canopy_off() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PBD_CANOPY_OFF").is_ok_and(|v| v.trim() == "1"))
}

/// The trees' reach by time (`intro-cutscene` design 58; owner, 2026-12-04:
/// "Just make sure the transition from no trees to trees is seamless"):
/// above the cutoff altitude no tree is drawn, and crossing it the trees
/// dissolve in, or out, over the trees' fade time instead of all at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeReach {
    /// How far on, 0..1.
    pub on: f32,
    /// Whether it is coming on (else going off).
    pub coming: bool,
    last_s: f32,
}

impl TreeReach {
    pub fn new(within: bool) -> Self {
        Self {
            on: if within { 1.0 } else { 0.0 },
            coming: within,
            last_s: f32::NAN,
        }
    }

    /// One frame at `now_s`, `within` the cutoff or not.
    pub fn step(&mut self, within: bool, now_s: f32, fade_s: f32) {
        let dt = if self.last_s.is_finite() {
            (now_s - self.last_s).clamp(0.0, 0.25)
        } else {
            0.0
        };
        self.last_s = now_s;
        self.coming = within;
        let rate = if fade_s > 1e-3 { dt / fade_s } else { 1.0 };
        self.on = if within {
            (self.on + rate).min(1.0)
        } else {
            (self.on - rate).max(0.0)
        };
    }
}

/// `flora_world.w`: a garden world's meadows' strength, f32 bits, nought
/// for a world without (`intro-cutscene` design 54; `planet_surface.wgsl`'s
/// `meadow_strength`).
pub(crate) fn meadow_word(meadows: Option<pbd_core::meadows::Meadows>) -> u32 {
    meadows.map_or(0, |m| m.strength.max(0.0).to_bits())
}

#[derive(Resource, Clone, ExtractResource)]
pub struct PlanetArt(pub Handle<Image>);

#[derive(Component, Clone, Copy, ExtractComponent)]
struct PlanetSurface;

/// Installs CPU generation, persistent storage buffers and actual GPU pipelines.
pub struct PlanetPlugin;

impl Plugin for PlanetPlugin {
    fn build(&self, app: &mut App) {
        // The detailed trees' kit builds on a thread of its own behind the
        // loading screen (`flora-v2` design 10.2).
        trees::prepare();
        app.add_plugins((crate::sea::SeaPlugin, shadow::SunShadowPlugin));
        water::install_eye_water(app);
        app.add_plugins((
            ExtractResourcePlugin::<PlanetBase>::default(),
            ExtractResourcePlugin::<lod::PlanetFine>::default(),
            ExtractResourcePlugin::<handover::LodHandover>::default(),
            // Its packed image, made in the same frame (`fine-set-upload`).
            ExtractResourcePlugin::<tier_gpu::FineGpu>::default(),
            ExtractResourcePlugin::<PlanetClock>::default(),
            // The sun moves now, so the render world needs this frame's, not
            // the one the pipeline was built with.
            ExtractResourcePlugin::<crate::sky::Sun>::default(),
            ExtractResourcePlugin::<PlanetArt>::default(),
            ExtractResourcePlugin::<water::EyeWaterState>::default(),
            ExtractResourcePlugin::<water::RainShadows>::default(),
            ExtractResourcePlugin::<water::LensDrops>::default(),
            ExtractResourcePlugin::<PlanetRenderFrame>::default(),
            ExtractComponentPlugin::<PlanetSurface>::default(),
            ExtractResourcePlugin::<bounce::BounceField>::default(),
            ExtractResourcePlugin::<bounce::LampBakeField>::default(),
            ExtractResourcePlugin::<lod::DuskRelight>::default(),
        ))
        .add_plugins(crate::night_lights::NightLightsPlugin)
        // What players took from the trees near the camera (`flora-v2`
        // design 12.5): felled trees and picked fruit the draw leaves out.
        .add_plugins(ExtractResourcePlugin::<crate::trees_taken::TreesTaken>::default())
        .init_resource::<crate::trees_taken::TreesTaken>()
        .add_systems(
            Update,
            (
                crate::trees_taken::refresh,
                // And the saplings planted where trees were felled, grown
                // back into them (`tree-saplings`).
                crate::trees_taken::grow_saplings,
            ),
        )
        // And what a hand took from the ground clutter (`gather-by-hand`).
        .add_plugins(ExtractResourcePlugin::<crate::clutter::ClutterTaken>::default())
        .init_resource::<crate::clutter::ClutterTaken>()
        .add_systems(Update, crate::clutter::refresh)
        // And the tree being chopped or punched, which shakes
        // (`tree-punch-shake`).
        .add_plugins(ExtractResourcePlugin::<crate::tree_shake::TreeShake>::default())
        .init_resource::<crate::tree_shake::TreeShake>()
        .init_resource::<bounce::BounceField>()
        .init_resource::<bounce::LampBakeField>()
        .init_resource::<lod::DuskRelight>()
        // The fine set's GPU image, after everything that makes a version
        // (`fine-set-upload` D2).
        .init_resource::<tier_gpu::PreparedGpu>()
        .init_resource::<tier_gpu::TierImageJob>()
        .add_systems(
            Last,
            tier_gpu::pack_fine_gpu.before(crate::settings::PacingSet),
        )
        // After the landing, which publishes the set's own bakes
        // (`baked-light-ease` 7.2): a bake begun before it would be of the
        // set it replaced.
        .add_systems(
            Update,
            (bounce::update_bounce, bounce::update_lamp_bake).after(lod::refresh_lod),
        )
        .init_resource::<PlanetClock>()
        .init_resource::<water::RainShadows>()
        .init_resource::<water::LensDrops>()
        .init_resource::<PlanetRenderFrame>()
        .init_resource::<lod::LodRefresh>()
        .init_resource::<lod::LodLookahead>()
        .init_resource::<lod::NearField>()
        .init_resource::<lod::DuskLamps>()
        .add_systems(Startup, create_planet)
        .add_systems(
            Update,
            (lod::switch_dusk_lamps, lod::relight_edits, lod::refresh_lod).chain(),
        )
        .add_systems(
            PostUpdate,
            (crate::render_origin::rebase, update_planet_frame)
                .chain()
                .before(TransformSystems::Propagate),
        )
        .add_systems(Update, |time: Res<Time>, mut clock: ResMut<PlanetClock>| {
            clock.0 = time.elapsed_secs();
        });
        weather_maps::build(app);
        splash::build(app);
        let render_app = app.sub_app_mut(RenderApp);
        render_app
            .init_resource::<SpecializedRenderPipelines<PlanetPipeline>>()
            .add_systems(RenderStartup, initialize_pipelines)
            .add_systems(
                Render,
                (
                    (upload_planet, upload_fine)
                        .chain()
                        .in_set(RenderSystems::PrepareResources),
                    prepare_views.in_set(RenderSystems::PrepareBindGroups),
                    queue_planet.in_set(RenderSystems::QueueMeshes),
                ),
            );
        water::build(render_app);
        ssr::build(render_app);
        reflect::build(render_app);
        splash::build_render(render_app);
        let mut graph = render_app.world_mut().resource_mut::<RenderGraph>();
        graph.add_node(PlanetComputeLabel, PlanetComputeNode::default());
        graph.add_node_edge(PlanetComputeLabel, bevy::render::graph::CameraDriverLabel);
    }
}

/// What the generator makes of the planet round a place: its base records,
/// the contact tier over them, and the fine set there with the world's
/// edits, built synchronously on every core so the walker has a tile to
/// stand on before its first tick. At launch, and when a load switches the
/// generator (`bigger-biomes` decision 8).
struct BuiltPlanet {
    base: Arc<Vec<GpuCell>>,
    contacts: PlanetContact,
    fine: Arc<lod::FineSet>,
    anchor: Vec3,
    /// Its base tiles' widths, measured with it (`tile_widths`), so putting
    /// it in place does not walk every cell on the main thread
    /// (`intro-cutscene` design 27).
    widths: (f32, f32, f32),
    /// Its fine set's GPU image, packed ahead on the thread that built it
    /// (`intro-cutscene` design 28: packed on the main thread as it went in,
    /// 9 to 19 ms of the switch's frame), with the reflections' reach it was
    /// packed for.
    gpu: Option<(Arc<tier_gpu::TierImage>, f32)>,
}

fn build_planet(
    near: Vec3,
    columns: &crate::config::ColumnSettings,
    scatter: &crate::config::ScatterSettings,
    edits: &pbd_core::edits::Edits,
    threads: usize,
) -> BuiltPlanet {
    let cells = topology::dual_sphere(lod::base_level() as u32);
    let base = Arc::new(lod::base_records(&cells));
    let mut contacts = PlanetContact::new(base.clone(), &cells);
    let anchor = contacts.find_land_near(near);
    // With the configured cross-fade ring, like every set after it
    // (`distance-lod-fade`).
    let fine = Arc::new(lod::generate_fine_live(
        anchor,
        lod::band_m(),
        lod::REGEN_DISTANCE_M,
        columns,
        edits,
        threads,
        None,
        scatter.lod_fade_width,
    ));
    // A world opened has every saved change in the set it opens on.
    lod::report_missing_edits(&fine, edits, "building the planet's first fine set");
    contacts.set_fine(&fine);
    let widths = tile_widths(&cells);
    BuiltPlanet {
        base,
        contacts,
        fine,
        anchor,
        widths,
        gpu: None,
    }
}

/// A planet built before `Startup`, on the loading thread, with the opened
/// world's towns' ground already installed (`loading-screen` decision 1).
/// `create_planet` takes it in place of building one, so the planet is built
/// once.
#[derive(Resource)]
pub struct PreparedPlanet(Option<BuiltPlanet>);

impl PreparedPlanet {
    /// What `create_planet` would build round `near`, built now, on this
    /// thread, with whatever ground is installed.
    pub fn build(
        near: Vec3,
        columns: &crate::config::ColumnSettings,
        scatter: &crate::config::ScatterSettings,
        edits: &pbd_core::edits::Edits,
    ) -> Self {
        Self(Some(build_planet(
            near,
            columns,
            scatter,
            edits,
            lod::build_threads(),
        )))
    }

    /// As [`Self::build`], on a quarter of the cores, for a planet built while
    /// the game is drawing (`intro-cutscene` design 23t): on every core it
    /// starved the main and render threads to 120 ms a frame.
    pub fn build_quietly(
        near: Vec3,
        columns: &crate::config::ColumnSettings,
        scatter: &crate::config::ScatterSettings,
        edits: &pbd_core::edits::Edits,
    ) -> Self {
        Self(Some(build_planet(
            near,
            columns,
            scatter,
            edits,
            lod::background_threads(),
        )))
    }

    /// MEASUREMENT (`intro-cutscene` design 28): about what a kept planet
    /// holds, bytes: its base records and their neighbours, its fine set's
    /// records, and its column tier's stacks.
    pub fn held_bytes(&self) -> usize {
        let Some(b) = &self.0 else {
            return 0;
        };
        let cell = std::mem::size_of::<GpuCell>();
        let fine: usize = b.fine.levels.iter().map(|l| l.capacity() * cell).sum();
        b.base.capacity() * (cell + 24)
            + fine
            + b.fine.finest_neighbors.capacity() * 24
            + b.fine.columns.columns.capacity() * std::mem::size_of::<pbd_core::column::Column>()
    }

    /// Where a new world's walker starts on this planet, from `direction`
    /// ([`crate::walking::new_world_start`]).
    pub fn new_world_start(&self, sea_radius: f32, direction: Vec3) -> Option<Vec3> {
        self.0
            .as_ref()
            .map(|b| crate::walking::new_world_start(&b.contacts, sea_radius, direction))
    }

    /// Hashes of what the planet is made of: the base records, every fine
    /// level's records and neighbours, and the column tier's records. Two
    /// planets with equal hashes drew and collided the same.
    pub fn digest(&self) -> [u64; 3] {
        use std::hash::{Hash, Hasher};
        let built = self.0.as_ref().expect("a prepared planet not yet taken");
        let hash = |bytes: &[&[u8]]| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for b in bytes {
                b.hash(&mut h);
            }
            h.finish()
        };
        let base = hash(&[bytemuck::cast_slice(&built.base)]);
        let mut fine: Vec<&[u8]> = built
            .fine
            .levels
            .iter()
            .map(|l| bytemuck::cast_slice::<GpuCell, u8>(l))
            .collect();
        fine.push(bytemuck::cast_slice(&built.fine.finest_neighbors));
        let fine = hash(&fine);
        let tier = hash(&[bytemuck::cast_slice(&built.fine.columns.records)]);
        [base, fine, tier]
    }

    /// Where the fine set is anchored.
    pub fn anchor(&self) -> Option<Vec3> {
        self.0.as_ref().map(|b| b.anchor)
    }

    /// Light its lamps as they will stand at `clock`'s hour over its anchor,
    /// from `was` (the lamps' state as it will be put in place): done here,
    /// on the thread that built it, so putting it in place does not relight
    /// the tier on the main thread (`intro-cutscene` design 27). Putting it
    /// in place relights it again only if the hour has moved since.
    pub fn light_for(&mut self, clock: pbd_core::daylight::Clock, was: bool) {
        let Some(built) = self.0.as_mut() else {
            return;
        };
        let lit = clock.is_dusk_lit(built.anchor, was);
        Arc::make_mut(&mut built.fine).columns.set_dusk(lit);
        built.contacts.set_fine(&built.fine);
        built.gpu = None;
    }

    /// Pack its fine set's GPU image now, on this thread, for the
    /// reflections' reach `reach_m` (`intro-cutscene` design 28), so putting
    /// it in place does not pack it on the main thread. Last, after
    /// [`Self::light_for`]: the image is of the set as it is.
    pub fn pack_gpu(&mut self, reach_m: f32) {
        if let Some(built) = self.0.as_mut() {
            let image = tier_gpu::TierImage::build(built.fine.clone(), reach_m);
            built.gpu = Some((Arc::new(image), reach_m));
        }
    }
}

/// Rebuild the planet for the generator a load just switched to, round
/// `near`, with the opened world's edits, and put it in place of the old one
/// in one step: nothing is ever removed, since a dozen systems take the
/// planet's resources as given. The fine set's version moves on from the old
/// one, and the base's generation too, so the render world uploads both; the
/// refresh in flight, begun on the old planet, is let go.
pub fn rebuild_planet(world: &mut World, near: Vec3) {
    let started = std::time::Instant::now();
    let columns = world.resource::<crate::config::ColumnSettings>().clone();
    let scatter = world.resource::<crate::config::ScatterSettings>().clone();
    let built = {
        let save = world.resource::<crate::saves::WorldSave>();
        // The docks' walls before the planet's flood (`vehicle-yards` design 22).
        crate::dock::prime(save);
        build_planet(near, &columns, &scatter, &save.edits, lod::build_threads())
    };
    install(world, built);
    info!(
        "planet rebuilt for generator {} round {:?} in {:.2}s",
        terrain::generator_version(),
        near,
        started.elapsed().as_secs_f64()
    );
}

/// Hand the pages of what has been freed back to the system, on a thread of
/// its own (`intro-cutscene` design 28). A planet's build on every core
/// allocates and frees gigabytes; macOS's allocator keeps a large freed
/// block's pages resident, marked reusable, until the system asks for them,
/// so the resident set stood gigabytes over what the game holds through
/// the whole voyage. Elsewhere it does nothing.
pub fn release_freed_memory(why: &'static str) {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        let _ = std::thread::Builder::new()
            .name("memory_relief".into())
            .spawn(move || {
                let began = std::time::Instant::now();
                // SAFETY: a null zone asks every zone; a goal of zero frees
                // all it can. It touches only the allocator's free pages.
                let freed = unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
                // what it reports is the zones' own count, which leaves out
                // the reusable pages it unmaps: the resident set shows those
                info!(
                    "MEMORY_RELIEF {why}: {:.0} MB in {:.1} ms",
                    freed as f64 / 1e6,
                    began.elapsed().as_secs_f64() * 1e3
                );
            });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = why;
}

/// Put a planet the loading thread built in place of the one standing, as
/// [`rebuild_planet`] does with one it builds: a world opened from the saves
/// page (`new-world-arrival` decision 2). False when it was taken already.
pub fn install_prepared(world: &mut World, mut prepared: PreparedPlanet) -> bool {
    let Some(built) = prepared.0.take() else {
        return false;
    };
    let anchor = built.anchor;
    install(world, built);
    info!(
        "planet put in place for generator {} round {anchor:?}",
        terrain::generator_version()
    );
    true
}

/// The live world's scale, measured: its base level's tiles off the real
/// topology, and the finest level's from them (each level halves the tile;
/// the test `measured_tile_width_follows_the_subdivision_law` holds the law).
/// Logged for every world put in place (`intro-cutscene` design 23x).
pub fn log_world_scale((narrowest, mean, widest): (f32, f32, f32)) {
    let to_finest = 2_f32.powi(i32::from(lod::finest_level() - lod::base_level()));
    info!(
        "World scale: generator {}, r={:.0} m, finest L{}: {:.3} m mean cell width \
         ({:.3}-{:.3} m), base L{} {:.2} m",
        terrain::generator_version(),
        planet_radius(),
        lod::finest_level(),
        mean / to_finest,
        narrowest / to_finest,
        widest / to_finest,
        lod::base_level(),
        mean,
    );
}

fn install(world: &mut World, built: BuiltPlanet) {
    // MEASUREMENT (`intro-cutscene` design 27): what putting a planet in
    // place costs the frame, by step.
    let began = std::time::Instant::now();
    log_world_scale(built.widths);
    let scaled = began.elapsed();
    // The lamps as they stand at the new anchor's hour, so the set goes in
    // lit as it will stay, not relit on the next frame (`intro-cutscene`
    // design 23t: a planet put in place at another world's landing).
    let was = world.resource::<lod::DuskLamps>().lit;
    let dusk = world
        .get_resource::<crate::sky::Sun>()
        .map_or(was, |sun| sun.clock.is_dusk_lit(built.anchor, was));
    world.resource_mut::<lod::DuskLamps>().lit = dusk;
    // lit for this hour already (a world built ahead), it goes in as it is,
    // with the GPU image packed for it
    let (fine, gpu) = if built.fine.columns.dusk() == dusk {
        (built.fine, built.gpu)
    } else {
        let mut fine = Arc::unwrap_or_clone(built.fine);
        fine.columns.set_dusk(dusk);
        (Arc::new(fine), None)
    };
    let mut contacts = built.contacts;
    contacts.set_fine(&fine);
    let reach = tier_gpu::reach_m(world.get_resource::<crate::config::LightingSettings>());
    if let Some((image, packed_for)) = gpu
        && packed_for.to_bits() == reach.to_bits()
        && Arc::ptr_eq(&image.set, &fine)
    {
        world.resource_mut::<tier_gpu::PreparedGpu>().0 = Some(image);
    }
    let generation = world.resource::<PlanetBase>().generation + 1;
    let version = world.resource::<lod::PlanetFine>().version + 1;
    let lamps = began.elapsed();
    world.insert_resource(PlanetBase {
        cells: built.base,
        generation,
    });
    world.insert_resource(contacts);
    world.insert_resource(lod::PlanetFine { set: fine, version });
    world.resource_mut::<lod::LodRefresh>().abandon();
    info!(
        "PLANET_INSTALL scale {:.1} ms, lamps {:.1} ms, in place {:.1} ms",
        scaled.as_secs_f64() * 1e3,
        (lamps - scaled).as_secs_f64() * 1e3,
        (began.elapsed() - lamps).as_secs_f64() * 1e3
    );
}

fn create_planet(
    mut commands: Commands,
    assets: Res<AssetServer>,
    flight: Res<crate::flight_view::FlightViewConfig>,
    columns: Res<crate::config::ColumnSettings>,
    scatter: Res<crate::config::ScatterSettings>,
    edits: Res<crate::saves::WorldSave>,
    prepared: Option<ResMut<PreparedPlanet>>,
) {
    let started = std::time::Instant::now();
    // Built already behind the loading screen, with the towns' ground in
    // place; otherwise (a test app, a run without the screen) built here.
    let taken = prepared.and_then(|mut p| p.0.take());
    if taken.is_some() {
        commands.remove_resource::<PreparedPlanet>();
    }
    let BuiltPlanet {
        base,
        contacts,
        fine,
        anchor,
        widths,
        ..
    } = taken.unwrap_or_else(|| {
        crate::dock::prime(&edits);
        build_planet(
            flight.spawn_direction,
            &columns,
            &scatter,
            &edits.edits,
            lod::build_threads(),
        )
    });
    let (narrowest, mean_width, widest) = widths;
    log_world_scale(widths);
    if !edits.edits.is_empty() {
        info!(
            "{} edits across {} cells loaded from the save",
            edits.edits.len(),
            edits.edits.cells()
        );
    }
    let fine_count: usize = fine.levels.iter().map(|l| l.len()).sum();
    info!(
        "Planet ready: base L{} {} columns, fine L{}-L{} {} columns around the spawn, \
         12 pentagons, {:.1} MiB records, {:.2}s generation",
        lod::base_level(),
        base.len(),
        lod::fine_levels()[0],
        lod::finest_level(),
        fine_count,
        ((base.len() + fine_count) * size_of::<GpuCell>()) as f64 / 1_048_576.,
        started.elapsed().as_secs_f64()
    );
    let tier = &fine.columns;
    let caves = tier
        .columns
        .iter()
        .filter(|column| column.drawn_runs().len() > 1)
        .count();
    let mouths = fine
        .finest_records()
        .iter()
        .filter(|cell| {
            let direction = Vec3::from_slice(&cell.direction_height[..3]);
            cell.direction_height[3] < surface_height(direction) - 0.5
        })
        .count();
    // What the light bake costs, measured rather than asserted: it decides
    // whether a dig can afford to relight the whole tier, which is what a dig
    // does.
    let lit = std::time::Instant::now();
    let mut relit = tier.clone();
    relit.relight();
    let relight_ms = lit.elapsed().as_secs_f64() * 1000.;
    let dark = relit
        .columns
        .iter()
        .enumerate()
        .flat_map(|(slot, col)| {
            (1..pbd_core::column::LAYERS).map(move |layer| (slot, layer, col.solid(layer)))
        })
        .filter(|&(slot, layer, solid)| !solid && relit.sky(slot, layer) == 0)
        .count();
    info!(
        "Column tier: anchor {anchor:?}, {} columns within {:.0} m of it, {caves} of them carrying a cave, \
         {mouths} records lowered by a mouth, \
         {:.2} runs mean, {:.2} MiB of records, \
         {dark} unlit air cells, light bake {relight_ms:.1} ms, {:.2} MiB of light",
        tier.columns.len(),
        columns.reach_m,
        tier.columns
            .iter()
            .map(|c| c.drawn_runs().len())
            .sum::<usize>() as f64
            / tier.columns.len().max(1) as f64,
        (tier.columns.len() * size_of::<column::GpuColumn>()) as f64 / 1_048_576.,
        (tier.columns.len() * column::LIGHT_WORDS * 4) as f64 / 1_048_576.,
    );
    info!(
        "Planet scale: r={:.0} m; base L{} gives {:.2} m mean tile width ({:.2}-{:.2} m), \
         the finest L{} {:.3} m underfoot within {:.0} m; {:.0} m elevation step; \
         the walker's eye is {:.2} m",
        planet_radius(),
        lod::base_level(),
        mean_width,
        narrowest,
        widest,
        lod::finest_level(),
        lod::tile_width_m(lod::finest_level()),
        lod::band_m()[3],
        ELEVATION_STEP,
        crate::walking::EYE_HEIGHT,
    );
    commands.insert_resource(contacts);
    commands.insert_resource(PlanetBase {
        cells: base,
        generation: 1,
    });
    commands.insert_resource(lod::PlanetFine {
        set: fine,
        version: 1,
    });
    commands.insert_resource(PlanetArt(assets.load_with_settings(
        "tilesets/atlas.png",
        |settings: &mut ImageLoaderSettings| settings.sampler = ImageSampler::nearest(),
    )));
    commands.spawn((
        Name::new("GPU hex planet"),
        PlanetSurface,
        SyncToRenderWorld,
    ));
}

/// Centre-to-centre spacing of two neighbouring columns, in metres: the
/// flat-to-flat width of the shared tile. A dual cell sits on a primal vertex
/// and two cells adjoin exactly when their vertices share a primal edge, so
/// this chord IS that edge scaled onto the body. Slope shading and the scale
/// readout both need it; one function so they cannot disagree.
fn tile_width(cell: &topology::DualCell, neighbor: &topology::DualCell) -> f32 {
    cell.direction.distance(neighbor.direction) * planet_radius()
}

/// Measured `(min, mean, max)` tile width over the whole globe, in metres.
/// The running total is `f64` on purpose: the shipped level sums about 3.9
/// million widths, and an `f32` accumulator stops resolving an addend of ~19
/// once the total passes 2^24, which silently reported 18.66 m for a globe
/// whose real mean is 18.89 m.
/// Reported at startup because the number that decides whether a 1.6 m walker
/// reads as human-sized is a property of the topology, not of a document: it
/// moves the moment `SUBDIVISIONS` or `planet_radius()` does.
fn tile_widths(cells: &[topology::DualCell]) -> (f32, f32, f32) {
    let (mut min, mut max, mut total, mut count) = (f32::MAX, 0f32, 0f64, 0u32);
    for cell in cells {
        for &neighbor in &cell.neighbors {
            let width = tile_width(cell, &cells[neighbor]);
            min = min.min(width);
            max = max.max(width);
            total += width as f64;
            count += 1;
        }
    }
    (min, (total / f64::from(count.max(1))) as f32, max)
}

#[derive(Clone, ShaderType)]
struct PlanetParams {
    clip_from_body: Mat4,
    camera: Vec4,
    sun: Vec4,
    // Sea-level radius, cell count, elapsed seconds, foliage range (zero disables it).
    settings: Vec4,
    // RGB water absorption per metre; w the sheet's radius (sea level less the
    // depth offset), which is where submerged shading starts.
    water_absorption: Vec4,
    // The colour submerged terrain converges to with depth.
    water_deep: Vec4,
    // Ground wetness, rain intensity, cloud cover over the player, lightning.
    weather: Vec4,
    // The terrain-wetness knobs from `weather.ron`, then the overcast ones.
    rain: [Vec4; 6],
    // Base record count and fine-region capacity; the fine regions follow the
    // base at that stride, two halves of four (`two-set-dissolve`); z the half
    // the current set is in, w spare.
    lod_offsets: UVec4,
    // Live record count per fine level of the current set.
    lod_counts: UVec4,
    // Player direction in the body frame; w the base level.
    lod: Vec4,
    // cos(band radius / R) per fine level, coarsest first.
    bands: Vec4,
    // Clutter reach and fade in metres, blade count, base shade.
    clutter: Vec4,
    // Clutter chances: grass, flower, rock, bush.
    clutter_chance: Vec4,
    // Clutter sizes in metres: blade height, blade half-width, rock, bush.
    clutter_size: Vec4,
    // Flower stem height, dead-shrub chance and twig length, spare.
    clutter_more: Vec4,
    // Column tier reach in metres (zero is off), the cave-darkening floor, the
    // metres of burial it reaches that floor over, and the cosine of twice the
    // reach: the ANGULAR gate the visibility pass gives a column tier cell.
    column: Vec4,
    // How deep the sod and the soil run, in metres, and two spares. Fed from
    // `pbd_core::column`, which is where the cells themselves are stacked: a
    // wall shows what a shovel would find, because both read these two numbers.
    ground: Vec4,
    // Which slot of `atlas.png` each biome draws from, in `Biome` order: ocean,
    // beach, fields, desert, then jungle, swamp, mountains, tundra. The shader
    // reads the biome off the cell it is already given, so a sheet per biome
    // costs one lookup and no second binding.
    tilesets: [UVec4; 2],
    // `detail-fade`: how far a tree dithers out before the edge of its band
    // or the foliage range, metres; the landing cross-fade's progress 0..1;
    // one while it runs; spare.
    fade: Vec4,
    // The partition the cross-fade dissolves from: its anchor (w spare) and
    // band cosines, as `lod` and `bands`.
    lod_prev: Vec4,
    bands_prev: Vec4,
    // Live record count per fine level of the set the landing dissolves from,
    // in the other half (`two-set-dissolve`); zero outside a dissolve, which
    // leaves that half idle. Then a spare lane.
    lod_counts_prev: UVec4,
    lod_spare: Vec4,
    // `distance-lod-fade`: the fine set's anchor (what the records' rings are
    // measured from; `lod` is now the fade centre), and the inner edges of the
    // bands' cross-fade rings, cosines, for the partition and the one a
    // landing dissolves from.
    anchor: Vec4,
    bands_in: Vec4,
    bands_prev_in: Vec4,
    // `lighting-model`: x one for the new model (L1, L2), yzw spare.
    light: Vec4,
    // The sky's light from all round (L2), nine SH coefficients for a clear
    // sky then nine for a full deck, in the local frame of the player's sun
    // elevation (`pbd_core::sky_light`); a fragment mixes them by the cover
    // over it and reads them in its own up-and-sun frame.
    sky_sh: [Vec4; 18],
    // The new wet film (`lighting-model`, wet ground): roughness wet and in a
    // puddle, how bright a lamp's highlight is, and one while the rain rings
    // follow the rain's intensity (the new model).
    wet: Vec4,
    // The lights nearest the camera, planet frame, w the level 0..1 (zero
    // ends the list): the wet film's lamp highlights.
    lamps: [Vec4; NEAR_LAMPS],
    // L8: x one while a wet face's reflected ray walks the columns, y how far
    // it walks, metres; L4: z the sun's bounce's strength now (zero: none,
    // or not baked for this set yet).
    reflect: Vec4,
    // L7: x how far the newest lamp bake has faded in, 0..1; y one where the
    // bake before it holds this set's slots, z one where the newest does; w
    // which half of the buffer is the newest.
    lamp_bake: Vec4,
    // L8 (10.2): the frame the screen trace's history holds, its
    // clip_from_body and its eye (w one once there is one).
    ssr_clip: Mat4,
    ssr_eye: Vec4,
    // `wet-near-detail`: x how far from the eye rain's fine detail is drawn,
    // metres; y the band it fades out over before that; z a plant's
    // darkening at full wetness (`flora-v2` 13.2); w spare.
    rain_near: Vec4,
    // `baked-light-ease` 7.3: the light field across a dusk or dawn relight:
    // x how far the newest half has blended in, 0..1; y which half is the
    // newest; z one while the other half holds the field it blends from;
    // w the far trees' baked relief, 0..1 (`tree-impostor-depth`).
    light_ease: Vec4,
    // `flora-v2` design 6: x tufts per cell (zero: the blades), y and z the
    // tuft's width and height, m; w how far round the year, 0..1.
    flora: Vec4,
    // x mushroom chance, y fern chance, zw spare.
    flora_more: Vec4,
    // Per biome, `Biome` order: fern weight, mushroom weight, flower colour
    // bits, one where deciduous (`pbd_core::flora::BIOME_FLORA`).
    flora_biome: [Vec4; 8],
    // Per biome: the tuft's three tones, `0xRRGGBB`, w one for red caps.
    tuft_ramps: [UVec4; 8],
    // `flora-v2` design 9.2, 9.6: per biome the mean of the leaves, bark and
    // stone tiles, `0xRRGGBB`; w the fruit its trees bear, as bits.
    plant_means: [UVec4; 8],
    // `intro-cutscene` 23y: the live world's tree mix per biome
    // (`pbd_core::flora_kit::Roster::packed_mix`), then x its cactus
    // density, y its krummholz species (0xff none), z its tallest tree's
    // reach, f32 bits; w its meadows' strength, f32 bits (design 54).
    tree_mix: [UVec4; 8],
    flora_world: UVec4,
    // Design 9.4, 9.6: x leaf fall, y gathered under trees, z leaf size, w
    // fruit chance.
    flora_fall: Vec4,
    // `flora-v2` 13.3: the trees' cross-fade by time (`TreeFade`): the point
    // it fades from with its progress 0..1, then the point it fades to (w 1).
    tree_fade: [Vec4; 2],
    // `night-lights-from-space`: x how many far lights `night_lights` holds,
    // yzw spare; then two vec4 a light (`night_lights::FarLights::pack`).
    // Last, so the visibility pass, which reads a prefix of this uniform,
    // never sees them.
    night: Vec4,
    night_lights: [Vec4; 2 * crate::night_lights::MAX_FAR_LIGHTS],
    // `flora-v2` design 12.5: the ids of the felled trees and of the trees
    // picked bare near the camera, four a lane, zero empty
    // (`trees_taken::TreesTaken`).
    felled: [UVec4; crate::trees_taken::FELLED / 4],
    picked: [UVec4; crate::trees_taken::PICKED / 4],
    // `gather-by-hand`: the cells with a piece a hand took, two a lane, each
    // its clutter id and a sink byte a piece (`clutter::ClutterTaken`).
    clutter_taken: [UVec4; crate::clutter::TAKEN_CELLS / 2],
    // `tree-punch-shake`: x the worked tree's id, y its last hit's time as
    // bits, z one once a tree is hit, w spare (`tree_shake::TreeShake`).
    shake: UVec4,
    // `glowing-mushrooms` design 8: the lights players carry, two vec4s a
    // light (`carried_light::CarriedLights::packed`).
    carried: [Vec4; 2 * crate::carried_light::MAX_CARRIED_LIGHTS],
    // `intro-cutscene` 23y round 3: the world's star's tint on its light
    // (ones on Tenebris). Last, so the passes that do not read it declare
    // the struct without it.
    sun_tint: Vec4,
    // `moonlight`: the moons' light (`moonlight::Moonlight::packed`): the
    // first's way (w one while it casts through the cascades), its light
    // (w its spread), then the second's. After `sun_tint`, for the same
    // reason.
    moons: [Vec4; 4],
    // `intro-cutscene` design 58, the far canopy: per biome its trees'
    // crown colour (linear) and the cells a tree covers from above
    // (`pbd_core::tree_kit::canopy`); then the cells it covers from the
    // side, four biomes a lane, and the trees' reach's timed fade: x how
    // far it has come 0..1, y one while it comes in, z one to draw the
    // canopy on the ground. After `moons`, for the same reason.
    canopy: [Vec4; 8],
    canopy_more: [Vec4; 3],
}

/// Words of one half of the light buffer: a level per cell, four to a word,
/// every slot of the column tier (`baked-light-ease` 7.3).
const LIGHT_HALF_WORDS: usize = column::COLUMN_CAPACITY as usize * column::LIGHT_WORDS;

/// How far the newest lamp bake shows over the one before it
/// (`baked-light-ease`): whole from its first frame when it came with its
/// set's landing (7.2), else the rule's blend from when it landed (7.7).
/// The trees' cross-fade by time (`flora-v2` 13.3; owner, 2026-11-16: "dithering
/// should either stay or go, dont have it linger if the player isnt moving").
///
/// Two points the camera stood at, `from` and `to`, body-local, and the fade
/// between them: the surface shader decides each tree's representation (near
/// model, mid cards, far cards, none) at both by hard thresholds, draws it
/// whole where they agree and dithers from the one to the other by the fade's
/// progress where they do not. A new fade starts only when the last has run
/// out and the camera has moved, so a still camera has `from == to` one fade
/// after it stops, and nothing is dithered. No state per tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeFade {
    pub from: Vec3,
    pub to: Vec3,
    start_s: f32,
    len_s: f32,
    last_s: f32,
    last_eye: Vec3,
    /// Whether `PBD_TREE_ARRIVE` has been applied.
    arrived: bool,
}

/// MEASUREMENT (`flora-v2` 13.3): `PBD_TREE_ARRIVE=<metres>@<seconds>`: at
/// that time on the planet clock the trees are taken as if the camera had
/// just come that far across the ground and stopped, so the ones it carried
/// across a threshold fade, and a capture run shows the frames 0, 0.3 and 2 s
/// after. It changes nothing else.
static TREE_ARRIVE: std::sync::LazyLock<Option<(f32, f32)>> = std::sync::LazyLock::new(|| {
    let spec = std::env::var("PBD_TREE_ARRIVE").ok()?;
    let (metres, at) = spec.split_once('@')?;
    let metres: f32 = metres.trim().parse().ok()?;
    let at: f32 = at.trim().parse().ok()?;
    (metres.is_finite() && metres > 0.0 && metres < TREE_FADE_JUMP_M && at.is_finite())
        .then_some((metres, at))
});

/// A camera that moves further than this in one frame has been put somewhere,
/// not walked or flown there: the trees are decided where it now is.
const TREE_FADE_JUMP_M: f32 = 200.0;

impl TreeFade {
    pub fn new(eye: Vec3, now_s: f32) -> Self {
        Self {
            from: eye,
            to: eye,
            start_s: now_s,
            len_s: 0.0,
            last_s: now_s,
            last_eye: eye,
            arrived: false,
        }
    }

    /// One frame: the camera at `eye` at `now_s`; the fade takes `fade_s`,
    /// shortened so `to` never trails a moving camera by more than `lag_m`.
    pub fn step(&mut self, eye: Vec3, now_s: f32, fade_s: f32, lag_m: f32) {
        let dt = now_s - self.last_s;
        let speed = if dt > 1e-4 {
            self.last_eye.distance(eye) / dt
        } else {
            0.0
        };
        self.last_s = now_s;
        self.last_eye = eye;
        if eye.distance(self.to) > TREE_FADE_JUMP_M || !eye.is_finite() {
            let arrived = self.arrived;
            *self = Self::new(eye, now_s);
            self.arrived = arrived;
            return;
        }
        if let Some((metres, at_s)) = *TREE_ARRIVE
            && !self.arrived
            && now_s >= at_s
            && let Some(up) = eye.try_normalize()
        {
            let across = Vec3::Y.cross(up).try_normalize().unwrap_or(Vec3::X);
            self.arrived = true;
            self.from = eye + across * metres;
            self.to = eye;
            self.start_s = now_s;
            self.len_s = fade_s;
            info!("TREE_ARRIVE {metres} m at {now_s:.2} s, fading over {fade_s} s");
            return;
        }
        if self.progress(now_s) < 1.0 {
            return;
        }
        self.from = self.to;
        if eye.distance(self.to) <= 0.01 {
            return;
        }
        let len = fade_s.min(lag_m / speed.max(1e-3));
        self.to = eye;
        self.start_s = now_s;
        self.len_s = len;
        if len <= 1e-3 {
            self.from = eye;
        }
    }

    /// How far the fade from `from` to `to` has come, 0..1; one when they agree.
    pub fn progress(&self, now_s: f32) -> f32 {
        if self.from == self.to || self.len_s <= 0.0 {
            1.0
        } else {
            ((now_s - self.start_s) / self.len_s).clamp(0.0, 1.0)
        }
    }

    /// The uniform's two lanes: `from` with the progress, `to` with a one.
    fn lanes(&self, now_s: f32) -> [Vec4; 2] {
        [self.from.extend(self.progress(now_s)), self.to.extend(1.0)]
    }
}

fn lamp_fade(at_once: bool, landed_s: f32, now_s: f32) -> f32 {
    if at_once {
        1.0
    } else {
        pbd_core::light::bake_blend(now_s - landed_s)
    }
}

/// The light field's blend across a relight, as `PlanetParams::light_ease`
/// carries it (`baked-light-ease` 7.3): the newest half, and the other blended
/// from while `blending`.
fn light_ease_state(newest: usize, blending: bool, from_s: f32, now_s: f32) -> Vec4 {
    let blend = if blending {
        pbd_core::light::bake_blend(now_s - from_s)
    } else {
        1.0
    };
    Vec4::new(blend, newest as f32, if blending { 1.0 } else { 0.0 }, 0.0)
}

/// Where a relit field goes on the GPU (`baked-light-ease` 7.3): into the
/// other half, blended from the one drawn now, only for a dusk or dawn relight
/// of the set drawn the frame before (the same columns, the version right
/// after it); anything else (an edit, a landing) overwrites the newest half
/// and is drawn whole at once. The half written, and whether it blends.
fn light_half(newest: usize, relight: bool, follows: bool, same_anchor: bool) -> (usize, bool) {
    if relight && follows && same_anchor {
        (1 - newest, true)
    } else {
        (newest, false)
    }
}

/// L7: the lamp bake's cross-fade, as `PlanetParams::lamp_bake` carries it.
fn lamp_bake_state(
    lighting: &crate::config::LightingSettings,
    planet: &PlanetGpu,
    fine: Option<&lod::PlanetFine>,
    now_s: f32,
) -> Vec4 {
    let Some(fine) = fine else {
        return Vec4::ZERO;
    };
    if !lighting.lamp_bake_on() {
        return Vec4::ZERO;
    }
    let valid = |half: usize| {
        planet.lamp_halves[half].is_some_and(|(_, anchor)| anchor.distance(fine.set.anchor) < 1e-3)
    };
    let new = planet.lamp_new;
    Vec4::new(
        lamp_fade(planet.lamp_at_once, planet.lamp_landed_s, now_s),
        if valid(1 - new) { 1.0 } else { 0.0 },
        if valid(new) { 1.0 } else { 0.0 },
        new as f32,
    )
}

/// L4: how strongly the bounce is drawn: none where the bake held is for a
/// set laid round another anchor, blended in by the rule after a bake for an
/// anchor no bounce was drawn for lands, and at full strength otherwise (a
/// set that brought its own bounce is drawn whole from its landing frame).
fn bounce_gain(
    lighting: &crate::config::LightingSettings,
    fine: Option<&lod::PlanetFine>,
    field: Option<&bounce::BounceField>,
    now_s: f32,
) -> f32 {
    let (Some(fine), Some(field)) = (fine, field) else {
        return 0.0;
    };
    if !lighting.bounce_on()
        || field.gpu.is_empty()
        || fine.set.anchor.distance(field.anchor) > 1e-3
    {
        return 0.0;
    }
    let fade = if field.fades {
        pbd_core::light::bake_blend(now_s - field.landed_s)
    } else {
        1.0
    };
    lighting.bounce_strength * fade
}

/// How many lights near the camera the terrain is told of.
pub(crate) const NEAR_LAMPS: usize = 8;

/// The lights of the column tier nearest `camera` (planet frame), nearest
/// first, within `reach` metres: the field's lamps, not its glowing flowers.
pub(crate) fn near_lamps(
    tier: &column::ColumnTier,
    camera: Vec3,
    reach: f32,
) -> [Vec4; NEAR_LAMPS] {
    // The nearest few, kept in order as they are found (`lighting-perf`
    // 2.5): no list of every lamp in reach is made and sorted each frame.
    // A tie keeps the lamp found first, as the stable sort it replaces did.
    let mut near = [(f32::INFINITY, Vec4::ZERO); NEAR_LAMPS];
    for l in tier
        .lamps()
        .iter()
        .filter(|l| l.level > pbd_core::flora::GLOW_FLOWER_LEVEL)
    {
        let at = l.direction * (planet_radius() + l.altitude);
        let d = at.distance_squared(camera);
        if d >= reach * reach || d >= near[NEAR_LAMPS - 1].0 {
            continue;
        }
        let at_rank = near.iter().position(|n| d < n.0).unwrap_or(NEAR_LAMPS - 1);
        near.copy_within(at_rank..NEAR_LAMPS - 1, at_rank + 1);
        near[at_rank] = (d, at.extend(l.level as f32 / pbd_core::light::MAX as f32));
    }
    near.map(|(_, lamp)| lamp)
}

/// The sky's light (`lighting-model` L2) for a sun at elevation sine `e`: a
/// clear sky's nine coefficients, then a full deck's. The ground under each
/// is lit by the sun that gets through it (`1 - 0.85 cover`, the mockup's).
///
/// Read off a table built once (513 elevations, each a projection of a few
/// hundred sky samples, about a tenth of a second in all) and interpolated:
/// the sun's elevation where the camera is changes every frame in flight,
/// and projecting per call cost two projections a frame on two threads.
pub(crate) fn sky_sh_pair(e: f32) -> [Vec4; 18] {
    use std::sync::OnceLock;
    const N: usize = 512;
    static TABLE: OnceLock<Vec<[Vec4; 18]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=N)
            .map(|k| {
                let e = -1.0 + 2.0 * k as f32 / N as f32;
                let sun = pbd_core::sky_light::sun_air(e);
                let mut out = [Vec4::ZERO; 18];
                for (half, cover) in [0.0f32, 1.0].into_iter().enumerate() {
                    let dim = 1.0 - 0.85 * cover;
                    let c = pbd_core::sky_light::sky_sh(e, cover, sun.map(|v| v * dim));
                    for (i, v) in c.iter().enumerate() {
                        out[half * 9 + i] = Vec3::from_array(*v).extend(0.0);
                    }
                }
                out
            })
            .collect()
    });
    let x = (e.clamp(-1.0, 1.0) + 1.0) * 0.5 * N as f32;
    let k = (x.floor() as usize).min(N - 1);
    let t = x - k as f32;
    // the night sky's fill raised by its gain (`LightingSettings::night_sky_fill`)
    // and, while the intro cutscene is over home, by its own (design 36)
    let night = night_fill_gain(night_sky_fill() * intro_night_fill(), e);
    // No air, no sky to light from (`intro-cutscene` 23y): an airless world's
    // shade is lit only by a faint scatter off its own ground, so its
    // shadows are hard and its sides take no sky's colour.
    // A thin or coloured sky lights the shade less, and in its colour (the
    // world's `sky_light`, ones on Tenebris).
    let sky = if crate::sky::airless() {
        Vec3::splat(AIRLESS_SKY_SHARE)
    } else {
        crate::sky::air_now().sky_light
    }
    .extend(1.0);
    std::array::from_fn(|i| table[k][i].lerp(table[k + 1][i], t) * sky * night)
}

/// The night sky's fill's gain, as `f32` bits (`LightingSettings::
/// night_sky_fill`, design 34): read by [`sky_sh_pair`], which the weather's
/// threads call too.
static NIGHT_SKY_FILL: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// Set the night sky's fill's gain (`lighting.ron`).
pub fn set_night_sky_fill(gain: f32) {
    NIGHT_SKY_FILL.store(gain.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The night sky's fill's gain.
pub fn night_sky_fill() -> f32 {
    f32::from_bits(NIGHT_SKY_FILL.load(std::sync::atomic::Ordering::Relaxed))
}

/// The cutscene's own night fill over home (`LightingSettings::
/// intro_night_fill`, `intro-cutscene` design 36), as `f32` bits: one in
/// play, eased in and out by the cutscene.
static INTRO_NIGHT_FILL: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// Set the cutscene's night fill (one is none).
pub fn set_intro_night_fill(gain: f32) {
    INTRO_NIGHT_FILL.store(gain.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The cutscene's night fill (one in play).
pub fn intro_night_fill() -> f32 {
    f32::from_bits(INTRO_NIGHT_FILL.load(std::sync::atomic::Ordering::Relaxed))
}

/// The sky's light's gain for a night fill of `gain` at the sun's height
/// `e`: one by day, `gain` at full night, by the night's share between.
pub fn night_fill_gain(gain: f32, e: f32) -> f32 {
    1.0 + (gain - 1.0) * pbd_core::sky_light::night(e)
}

/// What is left of the sky's light on a world with no air.
const AIRLESS_SKY_SHARE: f32 = 0.06;

/// The eight biome slots, in `Biome` order, packed two vec4s wide for the
/// uniform. Written here rather than in the shader because which sheet a
/// biome draws from is the app's answer and the shader's lookup.
fn tileset_slots() -> [UVec4; 2] {
    use pbd_core::planet_gen::Biome;
    let of = |b| terrain::tileset_slot(b);
    [
        UVec4::new(
            of(Biome::Ocean),
            of(Biome::Beach),
            of(Biome::Fields),
            of(Biome::Desert),
        ),
        UVec4::new(
            of(Biome::Jungle),
            of(Biome::Swamp),
            of(Biome::Mountains),
            of(Biome::Tundra),
        ),
    ]
}

#[derive(Resource)]
struct PlanetGpu {
    cells: Buffer,
    /// One record per column tier slot, rewritten with the fine set that built
    /// it. The tier is the innermost part of the finest band, so this is small:
    /// a few thousand slots of 48 bytes.
    columns: Buffer,
    /// The sky level of every cell of every column tier slot, four layers to a
    /// word. What a face's corner samples to find out how much daylight
    /// reached the air it opens onto.
    light: Buffer,
    /// Every layer's render code, per column tier slot: what a column-pass
    /// face wears. `ColumnTier::gpu_materials` packs it.
    materials: Buffer,
    /// Every column tier slot's unit direction (w spare): what the reflected
    /// ray's walk over the columns steps from one cell to the next by
    /// (`lighting-model` L8). `ColumnTier::gpu_centres` packs it.
    centres: Buffer,
    /// L4: the sun's bounce over the tier (`planet_bounce.rs`): per slot the
    /// base layer of its window, then its words; and which bake it holds.
    bounce: Buffer,
    bounce_version: u64,
    /// L7: the lamp bake, two halves (`planet_bounce::lamp_half_words` each):
    /// the newest bake, and the one before it that it cross-fades from. Per
    /// half the versions and the anchor it was baked for; which half is the
    /// newest, and when it landed.
    lamp_bake: Buffer,
    /// `flora-v2` design 10.2: the detailed trees' kit (`planet_trees.rs`).
    tree_kit: Buffer,
    /// L8 (10.2): the screen trace's history (`planet_ssr.rs`).
    #[allow(dead_code)]
    ssr: Texture,
    ssr_view: TextureView,
    lamp_halves: [Option<((u64, u64), Vec3)>; 2],
    lamp_new: usize,
    lamp_landed_s: f32,
    /// Whether the newest lamp bake came with its set's landing, and shows
    /// whole from its first frame (`baked-light-ease` 7.2).
    lamp_at_once: bool,
    /// `baked-light-ease` 7.3: the light buffer's newest half, whether the
    /// other is blended from (a dusk or dawn relight), since when, and the
    /// anchor of the set the newest was written for.
    light_new: usize,
    light_blending: bool,
    light_from_s: f32,
    light_anchor: Option<Vec3>,
    /// Record slots in the buffer: room for the largest base any carried
    /// world has (`intro-cutscene` 23x: 655,362 at level 8), then two halves
    /// of four fine regions (`two-set-dissolve`). The lists every view makes
    /// are this long, so a switch of world never remakes a buffer a bind
    /// group holds.
    slots: u32,
    /// The live base's records: the fine regions follow them, and the cull
    /// runs over [`PlanetGpu::live_slots`].
    base_count: u32,
    /// Which build of the base the buffer holds (`PlanetBase::generation`).
    base_generation: u64,
    /// Live records per fine level of the current set, in `fine_levels()`
    /// order.
    counts: [u32; 4],
    /// The half of the fine regions the current set is in (0 or 1). The other
    /// half holds the set the last landing replaced, which its dissolve draws
    /// the old partition from (`two-set-dissolve`).
    half: u32,
    /// Live records per fine level of the set in the other half.
    counts_prev: [u32; 4],
    /// The fine set version the regions hold.
    uploaded: u64,
    /// The partition the uploaded regions can serve: the anchor they were
    /// generated around and the radius each level is complete to. It is
    /// written here, beside the buffer, so the rule that decides what to HIDE
    /// and the records that REPLACE it can never come from different frames.
    lod: lod::LodParams,
    /// The partition the last landing replaced and when it landed, on the
    /// planet clock, while its dissolve runs (`detail-fade`,
    /// `two-set-dissolve`); none when no landing has dissolved since startup
    /// or a change of generator.
    lod_prev: Option<(lod::LodParams, f32)>,
    /// The next set that moves the partition lands at once: the first after
    /// startup (behind the loading screen), and the first on a new generator,
    /// whose other half holds another planet.
    fresh: bool,
    /// The handover bit the running dissolve marked its handed cells with
    /// (`lod-handover`), zero for none; and the cells, to re-mark the new
    /// half after a version written in place during the dissolve.
    handover_bit: u32,
    handed: std::sync::Arc<Vec<handover::Handed>>,
}

impl PlanetGpu {
    /// The slots the live planet uses: its base, then the two halves of the
    /// fine regions. The cull runs over these, not the buffer's room, so a
    /// level-11 world culls what it always did.
    fn live_slots(&self) -> u32 {
        self.base_count + 2 * FINE_REGIONS * lod::FINE_CAPACITY
    }
}

#[derive(Component)]
struct PlanetViewGpu {
    uniform: UniformBuffer<PlanetParams>,
    // Held by bind groups as well; retained explicitly to make lifetime clear.
    _visible: Buffer,
    _foliage: Buffer,
    _clutter: Buffer,
    _column_list: Buffer,
    _near: Buffer,
    _far: Buffer,
    /// Water cell IDs the visibility pass listed; the water pass draws them.
    water: Buffer,
    indirect: Buffer,
    draw_bind_group: BindGroup,
    foliage_bind_group: BindGroup,
    clutter_bind_group: BindGroup,
    column_bind_group: BindGroup,
    near_bind_group: BindGroup,
    far_bind_group: BindGroup,
    compute_bind_group: BindGroup,
    /// The fade centre (`distance-lod-fade`): the camera's ground point, held
    /// within the fine set's fit of its anchor and caught up at a bounded
    /// speed after a landing; the landing it last saw (its time on the planet
    /// clock); and where it stood when that set landed, which the landing's
    /// dissolve starts from. Keyed to the landing, not the version: an edit
    /// during a dissolve makes a version and must not move the old partition
    /// (`two-set-dissolve`).
    centre: Vec3,
    fitted: Option<f32>,
    fade_from: Vec3,
    last: std::time::Instant,
    last_camera: Vec3,
    /// The frame's clip_from_body: next frame's screen trace reads the
    /// history this frame leaves with it.
    last_clip: Mat4,
    /// What this frame's screen trace reprojects with (the history's frame),
    /// for the sea's trace as well as the terrain's.
    ssr_clip: Mat4,
    ssr_eye: Vec4,
    /// The trees' cross-fade by time (`flora-v2` 13.3).
    tree_fade: TreeFade,
    /// The trees' reach coming on and going off by time (design 58).
    tree_reach: TreeReach,
    /// Whether the capture runs this frame, so the next frame's traces have
    /// a history of the frame before them (`reflection-quality` 4).
    captured: bool,
}

/// The slowest the fade centre catches up with the camera after a landing,
/// m/s; it goes at twice the camera's own speed when that is faster.
const CENTRE_CATCH_UP_MPS: f32 = 30.0;

/// Fine regions per half of the cell buffer, one per fine level.
const FINE_REGIONS: u32 = 4;

/// Where fine level `k` of half `half` starts in the cell buffer, in records.
fn fine_region(base_count: u32, half: u32, k: usize) -> u64 {
    u64::from(base_count)
        + (u64::from(half) * u64::from(FINE_REGIONS) + k as u64) * u64::from(lod::FINE_CAPACITY)
}

/// The delta an upload may write (`fine-set-upload` D4): only one made from
/// the version the GPU holds, and never into the other half a dissolve
/// lands in, which holds an older set.
fn delta_on_base(
    delta: Option<&tier_gpu::Delta>,
    uploaded: u64,
    how: Landing,
) -> Option<&tier_gpu::Delta> {
    delta.filter(|d| d.base == uploaded && how != Landing::Dissolve)
}

/// What a fine set's upload does to the two halves (`two-set-dissolve`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Landing {
    /// The partition did not move (an edit, a relight): written over the
    /// current half in place; a running dissolve runs on.
    InPlace,
    /// It moved, at startup or on a new generator: drawn at once.
    AtOnce,
    /// It moved: written into the other half, and the old partition dissolves
    /// out of the half it was drawn from.
    Dissolve,
}

/// How a version lands, from whether it moved the partition and whether the
/// buffer has a partition it may dissolve from.
fn landing(moved: bool, fresh: bool) -> Landing {
    match (moved, fresh) {
        (false, _) => Landing::InPlace,
        (true, true) => Landing::AtOnce,
        (true, false) => Landing::Dissolve,
    }
}

/// `from` turned toward `to` by at most `angle` radians, on the unit sphere.
fn toward(from: Vec3, to: Vec3, angle: f32) -> Vec3 {
    let between = from.dot(to).clamp(-1.0, 1.0).acos();
    if between <= angle || between < 1e-7 {
        return to;
    }
    let axis = from.cross(to).normalize_or_zero();
    if axis == Vec3::ZERO {
        return from;
    }
    Quat::from_axis_angle(axis, angle.max(0.0)) * from
}

fn upload_planet(
    mut commands: Commands,
    base: Option<Res<PlanetBase>>,
    existing: Option<ResMut<PlanetGpu>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let Some(base) = base else {
        return;
    };
    if let Some(mut planet) = existing {
        // A switch of generator rebuilt the base: it is written over the old
        // one in the SAME buffer, which every view's bind group holds
        // (`bigger-biomes` decision 8). Another world's base may be a level
        // finer (`intro-cutscene` 23x): the buffer has room for the largest,
        // and the fine regions move to follow it, rewritten whole as the new
        // set lands. No cross-fade runs from the old planet's partition.
        if planet.base_generation != base.generation {
            let count = base.cells.len() as u32;
            assert!(
                count + 2 * FINE_REGIONS * lod::FINE_CAPACITY <= planet.slots,
                "a base of {count} records past the buffer's room"
            );
            planet.base_count = count;
            planet.counts = [0; 4];
            queue.write_buffer(
                &planet.cells,
                0,
                bytemuck::cast_slice(base.cells.as_slice()),
            );
            planet.base_generation = base.generation;
            planet.lod_prev = None;
            planet.counts_prev = [0; 4];
            planet.fresh = true;
        }
        return;
    }
    let base_count = base.cells.len() as u32;
    // Two halves of the four fine regions: the current set and the one the
    // last landing replaced, which its dissolve still draws
    // (`two-set-dissolve`), after room for the largest base.
    let slots = lod::base_capacity().max(base_count) + 2 * FINE_REGIONS * lod::FINE_CAPACITY;
    // Zero-initialised: an empty slot has degree zero and the compute pass
    // skips it, so the fine regions are inert until their first upload.
    let cells = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet columns: base level, then four fine bands"),
        size: slots as u64 * size_of::<GpuCell>() as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&cells, 0, bytemuck::cast_slice(base.cells.as_slice()));
    // Zero-initialised: a slot nothing has written is DARK, which is the safe
    // way round. A light buffer defaulting to full daylight would light every
    // cave in the tier on the frame before its bake arrived.
    // Two halves (`baked-light-ease` 7.3): the field drawn, and across a dusk
    // or dawn relight the field before it, which the shader blends from.
    let light = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet voxel light for the column tier, two halves"),
        size: 2 * LIGHT_HALF_WORDS as u64 * 4,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let materials = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet voxel materials for the column tier, then placed sheets"),
        // Two halves: every slot's render codes, then every slot's placed
        // sheets from `PLACED_SHEETS_BASE` (`placed-blocks-keep-material`).
        size: 2 * column::PLACED_SHEETS_BASE as u64 * 4,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bounce = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet sun bounce for the column tier"),
        size: column::COLUMN_CAPACITY as u64 * (1 + pbd_core::bounce::WORDS as u64) * 4,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let (ssr, ssr_view) = ssr::create_texture(&device);
    let lamp_bake = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet lamp bake for the column tier, two halves"),
        size: 2 * bounce::lamp_half_words(column::COLUMN_CAPACITY as usize) as u64 * 4,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let centres = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet voxel column centres for the column tier"),
        size: column::COLUMN_CAPACITY as u64 * 16,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    // Zero-initialised: every run word is the absent one, so a slot nothing has
    // written draws no face at all.
    let columns = device.create_buffer(&BufferDescriptor {
        label: Some("Persistent planet voxel columns for the column tier"),
        size: column::COLUMN_CAPACITY as u64 * size_of::<column::GpuColumn>() as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let tree_kit = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("Detailed trees: models, anchors, tiles and baked impostors"),
        contents: bytemuck::cast_slice(&trees::kit().words),
        usage: BufferUsages::STORAGE,
    });
    commands.insert_resource(PlanetGpu {
        tree_kit,
        light,
        materials,
        centres,
        bounce,
        bounce_version: u64::MAX,
        lamp_bake,
        ssr,
        ssr_view,
        lamp_halves: [None, None],
        lamp_new: 0,
        lamp_landed_s: 0.0,
        lamp_at_once: false,
        light_new: 0,
        light_blending: false,
        light_from_s: 0.0,
        light_anchor: None,
        cells,
        columns,
        slots,
        base_count,
        base_generation: base.generation,
        counts: [0; 4],
        half: 0,
        counts_prev: [0; 4],
        uploaded: 0,
        lod: lod::LodParams::base_only(),
        lod_prev: None,
        fresh: true,
        handover_bit: 0,
        handed: Default::default(),
    });
}

/// Rewrite the fine regions when a new fine set has landed. Each level's
/// records go at its own offset; the count is what the compute pass reads.
// Nine parameters: the six it had, the dissolve's length, which says
// whether a landing would cut a running dissolve short (`two-set-dissolve`),
// the dusk relight's version, whose light blends in (`baked-light-ease`),
// and the set's packed image (`fine-set-upload`).
#[allow(clippy::too_many_arguments)]
fn upload_fine(
    fine: Option<Res<lod::PlanetFine>>,
    planet: Option<ResMut<PlanetGpu>>,
    queue: Res<RenderQueue>,
    bounce: Option<Res<bounce::BounceField>>,
    lamps: Option<Res<bounce::LampBakeField>>,
    clock: Res<PlanetClock>,
    scatter: Option<Res<crate::config::ScatterSettings>>,
    relight: Option<Res<lod::DuskRelight>>,
    gpu: Option<Res<tier_gpu::FineGpu>>,
    handed: Option<Res<handover::LodHandover>>,
) {
    let (Some(fine), Some(mut planet)) = (fine, planet) else {
        return;
    };
    // L4: a new bake of the bounce goes up whenever one lands.
    if let Some(bounce) = bounce
        && bounce.version != planet.bounce_version
        && !bounce.gpu.is_empty()
    {
        let room = planet.bounce.size() as usize / 4;
        let words = &bounce.gpu[..bounce.gpu.len().min(room)];
        queue.write_buffer(&planet.bounce, 0, bytemuck::cast_slice(words));
        planet.bounce_version = bounce.version;
    }
    // L7: a new lamp bake goes into the older half, and the shader fades to
    // it from the other by the rule (`baked-light-ease` 7.7), or shows it
    // whole at once where it came with its set's landing (7.2).
    if let Some(lamps) = lamps
        && !lamps.gpu.is_empty()
        && planet.lamp_halves[planet.lamp_new].map(|h| h.0) != Some(lamps.version)
    {
        let half = 1 - planet.lamp_new;
        let words = bounce::lamp_half_words(column::COLUMN_CAPACITY as usize);
        let data = &lamps.gpu[..lamps.gpu.len().min(words)];
        queue.write_buffer(
            &planet.lamp_bake,
            (half * words * 4) as u64,
            bytemuck::cast_slice(data),
        );
        planet.lamp_halves[half] = Some((lamps.version, lamps.anchor));
        planet.lamp_new = half;
        planet.lamp_landed_s = clock.0;
        planet.lamp_at_once = lamps.with_set;
    }
    if planet.uploaded == fine.version {
        return;
    }
    // Only with its own image (`fine-set-upload` D4): made in the frame the
    // version was, so this waits only if something made a version after
    // `pack_fine_gpu` ran, and then draws the set it has, whole, for a frame.
    let Some(gpu) = gpu.filter(|g| g.version == fine.version) else {
        debug!("fine set version {} waits for its image", fine.version);
        return;
    };
    let follows = planet.uploaded.checked_add(1) == Some(fine.version);
    let timer = std::time::Instant::now();
    let old = planet.lod;
    let new = lod::LodParams::of(&fine.set);
    // An edit's new version, or the dusk relight's, keeps the anchor and the
    // bands; a landing moves them.
    let moved = old.player != new.player || old.bands != new.bands;
    let how = landing(moved, planet.fresh);
    if how == Landing::Dissolve {
        // The set the old partition was drawn from stays where it is, in the
        // half it was drawn from, for the dissolve to draw it whole
        // (`two-set-dissolve`); the new set goes into the other half, which
        // is idle once a dissolve has ended. `LodRefresh` holds a set that
        // lands inside a dissolve until it has, so this never cuts one short.
        let fade_s = scatter.as_ref().map_or(0.0, |s| s.lod_fade_s);
        if let Some((_, landed)) = planet.lod_prev
            && clock.0 - landed < fade_s
        {
            warn!(
                "LOD_FADE cut short: set version {} landed {:.2} s into a {fade_s:.1} s dissolve",
                fine.version,
                clock.0 - landed
            );
        }
        planet.counts_prev = planet.counts;
        planet.half = 1 - planet.half;
    }
    // The image of this version, made off the render thread
    // (`fine-set-upload`): written as it is, or only what changed since the
    // version the GPU holds. The light goes up with the records that decide
    // what it lights, and the materials with them (a face drawn from a stale
    // layer is a placed stone wearing the earth that was there before), all
    // in this one call: no frame draws half of a version.
    //
    // A dusk or dawn relight of the set drawn until now goes into the other
    // half and is blended in from this one (`baked-light-ease` 7.3);
    // anything else overwrites the newest half and is whole at once.
    let image = &gpu.image;
    let delta = delta_on_base(gpu.delta.as_deref(), planet.uploaded, how);
    let (half, blending) = light_half(
        planet.light_new,
        relight.is_some_and(|r| r.version == fine.version),
        follows,
        planet
            .light_anchor
            .is_some_and(|a| a.distance(fine.set.anchor) < 1e-3),
    );
    let light_whole = half != planet.light_new;
    let stride = size_of::<GpuCell>() as u64;
    let (base_count, cells_half) = (planet.base_count, planet.half);
    let mut bytes = [0usize; 6];
    let mut writes = 0usize;
    tier_gpu::tier_writes(image, delta, light_whole, |target, at, data| {
        let (buffer, offset, part) = match target {
            tier_gpu::Target::Level(k) => (
                &planet.cells,
                fine_region(base_count, cells_half, k) * stride + at,
                0,
            ),
            tier_gpu::Target::Records => (&planet.columns, at, 1),
            tier_gpu::Target::Light => {
                (&planet.light, (half * LIGHT_HALF_WORDS * 4) as u64 + at, 2)
            }
            tier_gpu::Target::Materials => (&planet.materials, at, 3),
            tier_gpu::Target::Sheets => (
                &planet.materials,
                (column::PLACED_SHEETS_BASE * 4) as u64 + at,
                4,
            ),
            tier_gpu::Target::Centres => (&planet.centres, at, 5),
        };
        queue.write_buffer(buffer, offset, data);
        bytes[part] += data.len();
        writes += 1;
    });
    for (k, level) in fine.set.levels.iter().enumerate() {
        planet.counts[k] = level.len().min(lod::FINE_CAPACITY as usize) as u32;
    }
    if !image.records.is_empty() {
        planet.light_new = half;
        planet.light_blending = blending;
        planet.light_from_s = clock.0;
        planet.light_anchor = Some(fine.set.anchor);
    }
    // MEASUREMENT (`cascade-perf`, `fine-set-upload`): what went up, at debug
    // level.
    debug!(
        "UPLOAD_PARTS {} in {:.2} ms, {writes} writes: levels {} records {} light {} materials {} sheets {} centres {} KiB",
        if delta.is_some() { "delta" } else { "whole" },
        timer.elapsed().as_secs_f64() * 1e3,
        bytes[0] / 1024,
        bytes[1] / 1024,
        bytes[2] / 1024,
        bytes[3] / 1024,
        bytes[4] / 1024,
        bytes[5] / 1024,
    );
    planet.uploaded = fine.version;
    match how {
        // The partition is the one a running dissolve dissolves into: it runs
        // on.
        Landing::InPlace => {}
        Landing::AtOnce => {
            planet.lod_prev = None;
            planet.counts_prev = [0; 4];
            planet.fresh = false;
        }
        Landing::Dissolve => {
            // Every landing dissolves the whole of the old partition, out of
            // its own records (`two-set-dissolve`): no ring is drawn from the
            // new partition alone, because none of the old one is drawn from
            // the new records.
            info!(
                "LOD_FADE dissolve: set version {} into half {}, the old partition from half {}",
                fine.version,
                planet.half,
                1 - planet.half
            );
            planet.lod_prev = Some((old, clock.0));
        }
    }
    // The column tier's handover (`lod-handover`): the cells whose record
    // this landing changed are marked in both halves, so they dissolve.
    let marking = handover::marking(
        how,
        planet.handover_bit,
        handed
            .filter(|h| h.version == fine.version)
            .map(|h| h.cells.clone()),
        planet.handed.clone(),
    );
    planet.handover_bit = marking.bit;
    planet.handed = marking.cells.clone();
    if marking.bit != 0 && (marking.old_half || marking.new_half) {
        let spare = (std::mem::offset_of!(GpuCell, spare) + 8) as u64;
        let finest = &fine.set.levels[3];
        let (now, before) = (planet.half, 1 - planet.half);
        for cell in marking.cells.iter() {
            if marking.new_half
                && let Some(record) = finest.get(cell.new as usize)
            {
                let at = (fine_region(base_count, now, 3) + u64::from(cell.new)) * stride + spare;
                queue.write_buffer(
                    &planet.cells,
                    at,
                    bytemuck::bytes_of(&(record.spare[2] | marking.bit)),
                );
            }
            if marking.old_half {
                let at =
                    (fine_region(base_count, before, 3) + u64::from(cell.old)) * stride + spare;
                queue.write_buffer(
                    &planet.cells,
                    at,
                    bytemuck::bytes_of(&(cell.old_spare | marking.bit)),
                );
            }
        }
    }
    planet.lod = new;
    lod::spent("render: fine-set upload", timer);
    // The other half of an edit's own log line: the version it made is the
    // version the GPU now draws. An edit whose version never appears here is
    // an edit nobody can see.
    debug!("fine set version {} uploaded", fine.version);
}

#[derive(Resource)]
struct PlanetPipeline {
    shader: Handle<Shader>,
    draw_layout: BindGroupLayoutDescriptor,
    compute_layout: BindGroupLayoutDescriptor,
    clear: CachedComputePipelineId,
    compact: CachedComputePipelineId,
}

fn draw_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "planet vertex pulling",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<PlanetParams>(false),
                storage_buffer_read_only_sized(false, NonZeroU64::new(size_of::<GpuCell>() as u64)),
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
                texture_2d(TextureSampleType::Float { filterable: false }),
                storage_buffer_read_only_sized(
                    false,
                    NonZeroU64::new(size_of::<column::GpuColumn>() as u64),
                ),
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
                storage_buffer_read_only_sized(false, NonZeroU64::new(16)),
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
                texture_2d(TextureSampleType::Float { filterable: false }),
                // `flora-v2` design 10.2: the detailed trees' kit.
                storage_buffer_read_only_sized(false, NonZeroU64::new(4)),
            ),
        ),
    )
}

fn compute_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "planet visible column compaction",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<PlanetParams>(false),
                storage_buffer_read_only_sized(false, NonZeroU64::new(size_of::<GpuCell>() as u64)),
                storage_buffer_sized(false, NonZeroU64::new(4)),
                storage_buffer_sized(false, NonZeroU64::new(INDIRECT_BYTES)),
                storage_buffer_sized(false, NonZeroU64::new(4)),
                storage_buffer_sized(false, NonZeroU64::new(4)),
                storage_buffer_sized(false, NonZeroU64::new(4)),
                storage_buffer_sized(false, NonZeroU64::new(4)),
                // The near trees, a region per species (design 10.5).
                storage_buffer_sized(false, NonZeroU64::new(NEAR_LIST_BYTES)),
                // The far forest's billboards (`intro-cutscene` design 41).
                storage_buffer_sized(false, NonZeroU64::new(4)),
            ),
        ),
    )
}

fn initialize_pipelines(
    mut commands: Commands,
    assets: Res<AssetServer>,
    cache: Res<PipelineCache>,
) {
    let draw_layout = draw_layout();
    let compute_layout = compute_layout();
    let compute_shader = assets.load("shaders/planet_visibility.wgsl");
    let compute = |entry: &'static str| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(Cow::Borrowed(entry)),
            layout: vec![compute_layout.clone()],
            shader: compute_shader.clone(),
            entry_point: Some(Cow::Borrowed(entry)),
            ..default()
        })
    };
    let clear = compute("clear_indirect");
    let compact = compute("compact_visible");
    commands.insert_resource(PlanetPipeline {
        shader: assets.load("shaders/planet_surface.wgsl"),
        draw_layout,
        compute_layout,
        clear,
        compact,
    });
}

impl SpecializedRenderPipeline for PlanetPipeline {
    /// MSAA samples, HDR, and whether L8's traces go to the half-size pass
    /// (`lighting-perf` 2.8): then the fragment writes the request and what a
    /// hit replaces beside the colour. Last, the depth pass (`memory-leak`
    /// cut 6): [`TerrainPass::Depth`] writes depth and no colour,
    /// [`TerrainPass::AfterDepth`] shades only what it left nearest.
    type Key = (u32, bool, bool, TerrainPass);
    fn specialize(&self, (samples, hdr, split, pass): Self::Key) -> RenderPipelineDescriptor {
        let write_mask = if pass == TerrainPass::Depth {
            ColorWrites::empty()
        } else {
            ColorWrites::ALL
        };
        let color = Some(ColorTargetState {
            format: if hdr {
                ViewTarget::TEXTURE_FORMAT_HDR
            } else {
                TextureFormat::bevy_default()
            },
            blend: None,
            write_mask,
        });
        let targets = if split {
            vec![
                color,
                Some(ColorTargetState {
                    format: reflect::REQUEST_FORMAT,
                    blend: None,
                    write_mask,
                }),
                Some(ColorTargetState {
                    format: reflect::REPLACED_FORMAT,
                    blend: None,
                    write_mask,
                }),
            ]
        } else {
            vec![color]
        };
        RenderPipelineDescriptor {
            label: Some(Cow::Borrowed("Opaque GPU hex world")),
            layout: vec![
                self.draw_layout.clone(),
                weather_maps::layout(),
                shadow::receiver_layout(),
            ],
            vertex: VertexState {
                shader: self.shader.clone(),
                entry_point: Some(Cow::Borrowed("vertex")),
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                entry_point: Some(Cow::Borrowed(if pass == TerrainPass::Depth {
                    "shadow_fragment"
                } else if split {
                    "fragment_split"
                } else {
                    "fragment"
                })),
                shader_defs: terrain_off_defs(),
                targets,
            }),
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                // After the depth pass every pixel's depth is already the
                // nearest: the colour pass only tests against it.
                depth_write_enabled: pass != TerrainPass::AfterDepth,
                depth_compare: CompareFunction::GreaterEqual,
                stencil: default(),
                bias: default(),
            }),
            multisample: MultisampleState {
                count: samples,
                ..default()
            },
            ..default()
        }
    }
}

/// Every authored number this pass reads, in one place.
///
/// Four `Res<...Settings>` that always travel together, and the reason they
/// are a struct is Bevy's own limit rather than taste: adding the sun took
/// this system to seventeen parameters, and the error says nothing whatever
/// about arguments - it says a function is "not a system set". That is the
/// missing-struct smell `CLAUDE.md` names, arriving exactly as it warns.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Tunables<'w> {
    water: Res<'w, crate::config::WaterSettings>,
    weather: Res<'w, crate::config::WeatherSettings>,
    scatter: Res<'w, crate::config::ScatterSettings>,
    columns: Res<'w, crate::config::ColumnSettings>,
    lighting: Res<'w, crate::config::LightingSettings>,
    /// The player's REFLECTIONS (`reflection-quality`).
    reflect_quality: Option<Res<'w, crate::config::ReflectQuality>>,
    /// The fine set, for the lights near the camera (`lighting-model`).
    fine: Option<Res<'w, lod::PlanetFine>>,
    /// L4: the bounce baked for it.
    bounce: Option<Res<'w, bounce::BounceField>>,
    /// Whether an overlay is showing: the map hides the clouds, and so their
    /// shadows.
    maps: Res<'w, weather_maps::WeatherMapsNow>,
    /// The night side's far lights (`night-lights-from-space`).
    far: Option<Res<'w, crate::night_lights::FarLights>>,
    /// The trees felled and picked near the camera (`flora-v2` 12.5).
    taken: Option<Res<'w, crate::trees_taken::TreesTaken>>,
    /// The ground clutter taken near the camera (`gather-by-hand`).
    clutter_taken: Option<Res<'w, crate::clutter::ClutterTaken>>,
    /// The tree being chopped or punched (`tree-punch-shake`).
    shake: Option<Res<'w, crate::tree_shake::TreeShake>>,
    /// The lights players carry (`glowing-mushrooms`).
    carried: Option<Res<'w, crate::carried_light::CarriedLights>>,
}

#[allow(clippy::too_many_arguments)]
fn prepare_views(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    cache: Res<PipelineCache>,
    pipeline: Res<PlanetPipeline>,
    planet: Option<Res<PlanetGpu>>,
    art: Option<Res<PlanetArt>>,
    images: Res<RenderAssets<GpuImage>>,
    clock: Res<PlanetClock>,
    sun: Res<crate::sky::Sun>,
    frame: Res<PlanetRenderFrame>,
    tunables: Tunables,
    weather: Res<crate::weather::Weather>,
    moonlight: Option<Res<crate::moonlight::Moonlight>>,
    mut views: Query<(Entity, &ExtractedView, Option<&mut PlanetViewGpu>), With<Msaa>>,
) {
    let water_settings = &tunables.water;
    let weather_settings = &tunables.weather;
    let scatter = &tunables.scatter;
    let columns = &tunables.columns;
    let lighting = &tunables.lighting;
    let level = tunables
        .reflect_quality
        .as_deref()
        .map_or_else(default, |q| q.0);
    let capture_on = lighting.reflect_capture_on(level);
    let Some(planet) = planet else {
        return;
    };
    let Some(atlas) = art.as_ref().and_then(|art| images.get(&art.0)) else {
        return;
    };
    for (entity, view, existing) in &mut views {
        let (camera_position, clip_from_body) = frame.camera_and_clip(
            &view.world_from_view,
            view.clip_from_view,
            view.clip_from_world,
        );
        // The trees' reach comes on and goes off by time (`intro-cutscene`
        // design 58): drawn while it is not wholly off, dissolving over the
        // trees' fade time as the cutoff is crossed.
        let mut tree_reach = existing.as_ref().map_or_else(
            || {
                TreeReach::new(
                    camera_position.length() - planet_radius() <= foliage_draw_cutoff_altitude(),
                )
            },
            |gpu| gpu.tree_reach,
        );
        tree_reach.step(
            camera_position.length() - planet_radius() <= foliage_draw_cutoff_altitude(),
            clock.0,
            if canopy_off() {
                0.0
            } else {
                scatter.tree_fade_s
            },
        );
        let foliage_range = if tree_reach.on > 0.0 {
            foliage_draw_distance()
        } else {
            0.
        };
        let w = &weather_settings;
        let (flora_biome, tuft_ramps, plant_means) = flora_tables();
        let (tree_mix, mut flora_world) = flora_world_tables(terrain_config().flora.roster());
        let (canopy, canopy_side) = canopy_tables();
        flora_world.w = meadow_word(terrain_config().meadows);
        let (felled, picked) = tunables
            .taken
            .as_deref()
            .map(crate::trees_taken::TreesTaken::packed)
            .unwrap_or_default();
        let clutter_taken = tunables
            .clutter_taken
            .as_deref()
            .map(crate::clutter::ClutterTaken::packed)
            .unwrap_or_default();
        let lod = &planet.lod;
        let landing = planet.lod_prev.map(|(_, landed)| landed);
        let mut tree_fade = existing.as_ref().map_or_else(
            || TreeFade::new(camera_position, clock.0),
            |gpu| gpu.tree_fade,
        );
        tree_fade.step(
            camera_position,
            clock.0,
            scatter.tree_fade_s,
            scatter.tree_fade_lag_m,
        );
        // The fade centre (`distance-lod-fade`): the ground under the camera,
        // held within what the records hold round the anchor, and caught up
        // after a landing at twice the camera's speed rather than jumping.
        let now = std::time::Instant::now();
        let anchor = lod.player;
        let fit = lod.fit_m / planet_radius();
        let target = toward(anchor, camera_position.normalize_or(anchor), fit);
        let (centre, fade_from) = match existing.as_ref() {
            Some(gpu) => {
                let dt = now.duration_since(gpu.last).as_secs_f32().min(0.5);
                let speed = gpu.last_camera.distance(camera_position) / dt.max(1e-3);
                let reach = (2.0 * speed).max(CENTRE_CATCH_UP_MPS) * dt / planet_radius();
                let centre = toward(anchor, toward(gpu.centre, target, reach), fit);
                let landed = gpu.fitted != landing;
                (centre, if landed { gpu.centre } else { gpu.fade_from })
            }
            None => (target, target),
        };
        // The landing's cross-fade (`detail-fade`): how far through it is, on
        // the planet clock (`two-set-dissolve`). The partition it dissolves
        // from stood round the fade centre as it was when the set landed
        // (`distance-lod-fade`), and is drawn from the other half's records,
        // which are live only while it runs.
        let (prev, prev_centre, fade_progress, fading, counts_prev) = match planet.lod_prev {
            Some((prev, landed)) if scatter.lod_fade_s > 0.0 => {
                let t = (clock.0 - landed) / scatter.lod_fade_s;
                if t < 1.0 {
                    (prev, fade_from, t.max(0.0), 1.0, planet.counts_prev)
                } else {
                    (*lod, centre, 1.0, 0.0, [0; 4])
                }
            }
            _ => (*lod, centre, 1.0, 0.0, [0; 4]),
        };
        trace!(
            "planet view {entity}: camera {camera_position:?}, lod player {:?}, base {} fine {:?}",
            lod.player, planet.base_count, planet.counts
        );
        let (night, night_lights) = tunables.far.as_ref().map_or(
            (
                Vec4::ZERO,
                [Vec4::ZERO; 2 * crate::night_lights::MAX_FAR_LIGHTS],
            ),
            |far| far.pack(sun.direction(), camera_position, planet_radius()),
        );
        // An ecumenopolis's far city at night (`intro-cutscene` 23y): its
        // brightness, its points' spacing and where it is gone near the eye.
        let night = match terrain_config().ecumenopolis {
            Some(_) => {
                let [gain, spacing, near] = crate::ecumenopolis::FAR_FIELD;
                Vec4::new(night.x, gain, spacing, near)
            }
            None => night,
        };
        let params = PlanetParams {
            clip_from_body,
            camera: camera_position.extend(1.),
            sun: sun.direction().extend(1.),
            settings: Vec4::new(
                planet_radius(),
                planet.live_slots() as f32,
                clock.0,
                foliage_range,
            ),
            // The DOWNWELLING (`ocean-environments` B2): the seabed's light is
            // the daylight arriving at its depth. The lane keeps its name; its
            // only reader is that light, and the sea radius in w.
            water_absorption: Vec3::from_array(water_settings.downwell_per_m)
                .extend(planet_radius() - water_settings.depth_offset_m),
            // w spare (it was the tide at the camera, which `no-tides`
            // removed).
            water_deep: Vec3::from_array(water_settings.deep_color).extend(0.0),
            weather: Vec4::new(
                weather.wetness,
                // The rain's rings and sheen are water's: none in snow.
                weather.liquid(),
                weather.cover,
                // Lightning, as the ground takes it: the strike's brightness
                // now times `lightning_ground`.
                weather.flash.w * w.lightning_ground,
            ),
            rain: [
                Vec4::new(
                    w.rain_ripple_scale,
                    w.rain_ripple_strength,
                    w.rain_flow_across,
                    w.rain_flow_down,
                ),
                Vec4::new(
                    w.rain_flow_speed,
                    w.rain_flow_strength,
                    w.rain_wave_scale,
                    w.rain_wave_strength,
                ),
                Vec4::new(
                    w.rain_wave_speed,
                    w.rain_wet_darken,
                    w.rain_mirror_strength,
                    w.rain_glint_power,
                ),
                Vec4::new(
                    w.rain_glint_strength,
                    w.rain_puddle_scale_m,
                    w.rain_puddle_share,
                    w.rain_grass_rings,
                ),
                Vec4::new(
                    w.overcast_sun_dim,
                    w.overcast_amb_dim,
                    w.cloud_fog_add,
                    w.rain_fog_mult,
                ),
                // The sky's own overcast pair, for the sky colour the ground
                // hazes toward and mirrors: the same greying the dome takes.
                // z: how much air the world has to haze and to glow at its
                // limb, one, or none on an airless world (`intro-cutscene`
                // 23y).
                Vec4::new(
                    w.overcast_sky_blue_cut,
                    w.overcast_sky_dim,
                    if crate::sky::airless() {
                        0.
                    } else {
                        crate::sky::air_now().haze
                    },
                    // w: another world's sheets are drawn, so its ground
                    // fades to their own palette at range.
                    if terrain::sheets_overridden() { 1. } else { 0. },
                ),
            ],
            lod_offsets: UVec4::new(
                planet.base_count,
                lod::FINE_CAPACITY,
                planet.half,
                planet.handover_bit,
            ),
            lod_counts: UVec4::from_array(planet.counts),
            lod: centre.extend(lod::base_level() as f32),
            bands: lod.bands,
            clutter: Vec4::new(
                // Clutter rides the foliage cutoff: above it no cell of the
                // finest tier is near enough to grow anything, and one gate
                // for both keeps them from disagreeing about that.
                if foliage_range == 0. {
                    0.
                } else {
                    scatter.clutter_radius_m
                },
                scatter.clutter_fade_m,
                scatter.grass_blades,
                scatter.grass_base_shade,
            ),
            clutter_chance: Vec4::new(
                scatter.grass_chance,
                scatter.flower_chance,
                scatter.rock_chance,
                scatter.bush_chance,
            ),
            clutter_size: Vec4::new(
                scatter.grass_height_m,
                scatter.grass_blade_w_m,
                scatter.rock_size_m,
                scatter.bush_size_m,
            ),
            clutter_more: Vec4::new(
                scatter.flower_height_m,
                scatter.shrub_chance,
                scatter.shrub_size_m,
                // Where the ground's cloud shadows are cast from: a radius a
                // third of the way up the cloud layer.
                crate::sky::cloud_radius() + crate::sky::CLOUD_THICKNESS * 0.35,
            ),
            column: Vec4::new(
                // The tier rides the foliage cutoff for the same reason the
                // clutter does: above it nothing of the finest tier is near
                // enough to be looked into, and one gate keeps them in step.
                if foliage_range == 0. {
                    0.
                } else {
                    columns.reach_m
                },
                // Two lanes the burial stand-in used. It is gone: the voxel
                // field in `skylight` is what darkens a cave now, and a knob
                // nothing reads is a knob the next reader has to prove dead.
                0.,
                0.,
                (2.0 * columns.reach_m / planet_radius()).cos(),
            ),
            ground: Vec4::new(
                pbd_core::column::SOD_DEPTH_M,
                pbd_core::column::SOIL_DEPTH_M,
                terrain::snow_slot() as f32,
                if tunables.maps.overlay_kind.is_some() {
                    0.0
                } else {
                    w.cloud_shadow
                },
            ),
            tilesets: tileset_slots(),
            fade: Vec4::new(scatter.tree_fade_m, fade_progress, fading, 0.0),
            lod_prev: prev_centre.extend(0.0),
            bands_prev: prev.bands,
            lod_counts_prev: UVec4::from_array(counts_prev),
            // Caustics on the seabed (`ocean-environments` B5): strength,
            // the web's cell m, the depth they are gone by m. The lane is the
            // visibility pass's spare; it reads none of it.
            lod_spare: Vec4::new(
                water_settings.caustics,
                water_settings.caustic_cell_m,
                water_settings.caustic_fade_m,
                // The visibility pass lists the sea sheet over every cell
                // whose ground is under this height, m over the radius: the
                // high-water line, the CPU's own (`planet::column::sheet_listed`),
                // so the sheet runs on to the shore and never stands as a lip
                // (B7, `no-tides`).
                crate::planet::terrain::high_water_m(),
            ),
            anchor: anchor.extend(0.0),
            bands_in: lod.bands_in,
            bands_prev_in: prev.bands_in,
            light: Vec4::new(
                if lighting.new_model_on() { 1.0 } else { 0.0 },
                lighting.lamp_glow,
                lighting.shadow_spread(),
                lighting.shadow_cover_soften,
            ),
            sky_sh: sky_sh_pair(camera_position.normalize_or(Vec3::Y).dot(sun.direction())),
            wet: Vec4::new(
                w.rain_wet_roughness,
                w.rain_puddle_roughness,
                w.rain_lamp_specular,
                if lighting.new_model_on() { 1.0 } else { 0.0 },
            ),
            lamps: tunables
                .fine
                .as_ref()
                .map(|fine| near_lamps(&fine.set.columns, camera_position, 32.0))
                .unwrap_or([Vec4::ZERO; NEAR_LAMPS]),
            // x the voxel walk, w the screen trace (`PBD_REFLECT` and the
            // player's REFLECTIONS), y their reach.
            reflect: Vec4::new(
                if lighting.reflect_walk_on(level) {
                    1.0
                } else {
                    0.0
                },
                lighting.reflect_reach_m(level),
                bounce_gain(
                    lighting,
                    tunables.fine.as_deref(),
                    tunables.bounce.as_deref(),
                    clock.0,
                ),
                if lighting.reflect_screen_on(level) {
                    1.0
                } else {
                    0.0
                },
            ),
            lamp_bake: lamp_bake_state(lighting, &planet, tunables.fine.as_deref(), clock.0),
            ssr_clip: existing
                .as_ref()
                .map_or(Mat4::IDENTITY, |gpu| gpu.last_clip),
            rain_near: Vec4::new(
                w.rain_detail_reach_m,
                w.rain_detail_fade_m,
                w.rain_plant_darken,
                0.0,
            ),
            light_ease: light_ease_state(
                planet.light_new,
                planet.light_blending,
                planet.light_from_s,
                clock.0,
            )
            .with_w(scatter.tree_impostor_relief),
            flora: Vec4::new(
                scatter.tuft_count,
                scatter.tuft_width_m,
                scatter.tuft_height_m,
                sun.clock.year_fraction() as f32,
            ),
            flora_more: Vec4::new(
                scatter.mushroom_chance,
                scatter.fern_chance,
                scatter.tree_near_m,
                scatter.tree_mid_m,
            ),
            flora_biome,
            tuft_ramps,
            plant_means,
            tree_mix,
            flora_world,
            flora_fall: Vec4::new(
                scatter.leaf_fall,
                scatter.leaf_under,
                scatter.leaf_size,
                scatter.fruit_chance,
            ),
            tree_fade: tree_fade.lanes(clock.0),
            night,
            night_lights,
            felled,
            picked,
            clutter_taken,
            shake: tunables
                .shake
                .as_deref()
                .map_or(UVec4::ZERO, crate::tree_shake::TreeShake::lane),
            carried: tunables.carried.as_deref().map_or(
                [Vec4::ZERO; 2 * crate::carried_light::MAX_CARRIED_LIGHTS],
                crate::carried_light::CarriedLights::packed,
            ),
            sun_tint: crate::sky::air_now().sun.extend(1.0),
            moons: moonlight
                .as_deref()
                .map_or([Vec4::ZERO; 4], crate::moonlight::Moonlight::packed),
            canopy,
            canopy_more: [
                canopy_side[0],
                canopy_side[1],
                Vec4::new(
                    tree_reach.on,
                    if tree_reach.coming { 1.0 } else { 0.0 },
                    if canopy_off() { 0.0 } else { 1.0 },
                    0.0,
                ),
            ],
            // w: there is a history to read, so not while the capture is off,
            // nor the frame it comes back on (REFLECTIONS raised from OFF):
            // the history is then of a frame from before (`reflection-quality`
            // 4).
            ssr_eye: existing.as_ref().map_or(Vec4::ZERO, |gpu| {
                gpu.last_camera
                    .extend(if capture_on && gpu.captured { 1.0 } else { 0.0 })
            }),
        };
        let (ssr_clip, ssr_eye) = (params.ssr_clip, params.ssr_eye);
        if let Some(mut gpu) = existing {
            gpu.ssr_clip = ssr_clip;
            gpu.ssr_eye = ssr_eye;
            gpu.captured = capture_on;
            gpu.uniform.set(params);
            gpu.uniform.write_buffer(&device, &queue);
            gpu.centre = centre;
            gpu.fitted = landing;
            gpu.fade_from = fade_from;
            gpu.last = now;
            gpu.last_camera = camera_position;
            gpu.last_clip = clip_from_body;
            gpu.tree_fade = tree_fade;
            continue;
        }
        let mut uniform = UniformBuffer::from(params);
        uniform.write_buffer(&device, &queue);
        // The terrain and foliage lists hold a cell twice while a landing
        // cross-fades, once per partition (`detail-fade`).
        let visible = device.create_buffer(&BufferDescriptor {
            label: Some("GPU visible planet column IDs"),
            size: planet.slots as u64 * 8,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let indirect = device.create_buffer(&BufferDescriptor {
            label: Some(
                "GPU planet indirect draws: terrain, foliage, water, clutter, columns, near trees",
            ),
            size: INDIRECT_BYTES,
            usage: BufferUsages::STORAGE | BufferUsages::INDIRECT | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &indirect,
            NEAR_ARGS_OFFSET,
            bytemuck::cast_slice(&near_args()),
        );
        let near = device.create_buffer(&BufferDescriptor {
            label: Some("GPU near detailed tree IDs, a region per species"),
            size: NEAR_LIST_BYTES,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let foliage = device.create_buffer(&BufferDescriptor {
            label: Some("GPU nearby foliage column IDs"),
            size: planet.slots as u64 * 8,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        // The far forest's billboards (`intro-cutscene` design 41).
        debug_assert!(planet.slots <= 1 << FAR_INDEX_BITS);
        let far = device.create_buffer(&BufferDescriptor {
            label: Some("GPU far forest billboards"),
            size: FAR_TREE_CAP * 4,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        // Two entries a cell as well: the sea sheet dissolves with the ground
        // at a landing (`two-set-dissolve`).
        let water = device.create_buffer(&BufferDescriptor {
            label: Some("GPU visible water cell IDs"),
            size: planet.slots as u64 * 8,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let column_list = device.create_buffer(&BufferDescriptor {
            label: Some("GPU visible column tier cell IDs"),
            size: planet.slots as u64 * 4,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let clutter = device.create_buffer(&BufferDescriptor {
            label: Some("GPU nearby ground clutter column IDs"),
            size: planet.slots as u64 * 4,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        // One bind group per instance list, all reading the same records: what a
        // draw differs in is WHICH cells it is given, never what it may read.
        let view_bind_group = |label: &'static str, list: &Buffer| {
            device.create_bind_group(
                Some(label),
                &cache.get_bind_group_layout(&pipeline.draw_layout),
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
        let draw_bind_group = view_bind_group("planet surface view", &visible);
        let compute_bind_group = device.create_bind_group(
            Some("planet visibility view"),
            &cache.get_bind_group_layout(&pipeline.compute_layout),
            &BindGroupEntries::sequential((
                &uniform,
                planet.cells.as_entire_binding(),
                visible.as_entire_binding(),
                indirect.as_entire_binding(),
                foliage.as_entire_binding(),
                water.as_entire_binding(),
                clutter.as_entire_binding(),
                column_list.as_entire_binding(),
                near.as_entire_binding(),
                far.as_entire_binding(),
            )),
        );
        let far_bind_group = view_bind_group("planet far forest view", &far);
        let foliage_bind_group = view_bind_group("planet foliage view", &foliage);
        let clutter_bind_group = view_bind_group("planet clutter view", &clutter);
        let column_bind_group = view_bind_group("planet column view", &column_list);
        let near_bind_group = view_bind_group("planet near trees view", &near);
        commands.entity(entity).insert(PlanetViewGpu {
            uniform,
            _visible: visible,
            _foliage: foliage,
            _clutter: clutter,
            _column_list: column_list,
            _near: near,
            _far: far,
            water,
            indirect,
            draw_bind_group,
            foliage_bind_group,
            clutter_bind_group,
            column_bind_group,
            near_bind_group,
            far_bind_group,
            compute_bind_group,
            centre,
            fitted: landing,
            fade_from,
            last: now,
            last_camera: camera_position,
            last_clip: clip_from_body,
            ssr_clip,
            ssr_eye,
            tree_fade,
            tree_reach,
            captured: capture_on,
        });
    }
}

/// The terrain's pipeline for a view, and whether it leaves L8's traces to
/// the half-size pass: `planet_reflect.rs`'s node draws with it.
#[derive(Component)]
struct PlanetDraw {
    pipeline: CachedRenderPipelineId,
    /// The depth-only pass drawn first (`memory-leak` cut 6), when on.
    depth: Option<CachedRenderPipelineId>,
    /// With the depth pass on, the far forest's billboards are drawn last by
    /// this one-pass pipeline instead (`intro-cutscene` design 47).
    far: Option<CachedRenderPipelineId>,
    split: bool,
}

/// Which of the terrain's passes a pipeline draws (`memory-leak` cut 6).
/// The terrain shades each pixel about four times over in one pass: the
/// ground, the trees and the clutter overlap, and a fragment is shaded
/// before what is in front of it has written its depth. Drawn once first
/// for depth alone, then for colour with depth writes off, the GPU's early
/// depth test leaves every hidden fragment unshaded. The same nearest
/// surface wins each pixel. `PBD_TERRAIN_DEPTH_OFF` draws it in one pass
/// as before, for an A/B.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum TerrainPass {
    /// One pass, depth and colour together.
    Single,
    /// Depth only, no colour.
    Depth,
    /// Colour, tested against the depth pass's depth, writing none.
    AfterDepth,
}

fn depth_pass_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PBD_TERRAIN_DEPTH_OFF").is_none())
}

/// The terrain draws in a pass of its own (`lighting-perf` 2.8,
/// `planet_reflect.rs`), between Bevy's transmissive and transparent passes:
/// where it drew before as the transparent phase's first item, so after the
/// opaque towns and before every transparent mesh.
#[allow(clippy::too_many_arguments)]
fn queue_planet(
    mut commands: Commands,
    pipeline: Res<PlanetPipeline>,
    mut specialized: ResMut<SpecializedRenderPipelines<PlanetPipeline>>,
    cache: Res<PipelineCache>,
    lighting: Option<Res<crate::config::LightingSettings>>,
    quality: Option<Res<crate::config::ReflectQuality>>,
    views: Query<(Entity, &ExtractedView, &Msaa)>,
    surfaces: Query<(), With<PlanetSurface>>,
) {
    if surfaces.is_empty() {
        for (entity, _, _) in &views {
            commands.entity(entity).remove::<PlanetDraw>();
        }
        return;
    }
    let level = quality.map_or_else(default, |q| q.0);
    let split_on = lighting.as_ref().is_some_and(|l| l.reflect_split_on(level));
    let split_possible = lighting.is_some_and(|l| l.reflect_split_possible());
    for (entity, view, msaa) in &views {
        // The half-size passes are built for the camera's MSAA and HDR
        // target; any other view traces inline.
        let fits = msaa.samples() == reflect::SAMPLES && view.hdr;
        let split = split_on && fits;
        // The other entry too, so a REFLECTIONS level switched in play finds
        // its pipeline compiled behind the loading screen
        // (`reflection-quality` 4); after the first frame a cache lookup.
        let colour = if depth_pass_on() {
            TerrainPass::AfterDepth
        } else {
            TerrainPass::Single
        };
        if split_possible && fits {
            specialized.specialize(
                &cache,
                &pipeline,
                (msaa.samples(), view.hdr, !split, colour),
            );
        }
        let depth = depth_pass_on().then(|| {
            specialized.specialize(
                &cache,
                &pipeline,
                (msaa.samples(), view.hdr, split, TerrainPass::Depth),
            )
        });
        // The far forest's billboards test and write depth in one pass of
        // their own after the colour pass (`intro-cutscene` design 47): one
        // pipeline decides both a billboard pixel's depth and its colour.
        let far = depth_pass_on().then(|| {
            specialized.specialize(
                &cache,
                &pipeline,
                (msaa.samples(), view.hdr, split, TerrainPass::Single),
            )
        });
        let pipeline =
            specialized.specialize(&cache, &pipeline, (msaa.samples(), view.hdr, split, colour));
        commands.entity(entity).insert(PlanetDraw {
            pipeline,
            depth,
            far,
            split,
        });
    }
}

/// One of the terrain's indirect draws.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TerrainDraw {
    Ground,
    Trees,
    Near,
    Far,
    Clutter,
    Column,
}

/// Which of the terrain's draws a pass makes (`intro-cutscene` design 47).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TerrainDraws {
    /// Every draw: the one-pass terrain (`PBD_TERRAIN_DEPTH_OFF`).
    All,
    /// Every draw but the far forest's billboards: the depth pass and the
    /// colour pass after it. A billboard dropped by its band's screen-door
    /// in one of those pipelines and kept in the other left its depth with
    /// no colour, black dots along the band's ring; so the billboards are
    /// not drawn there at all.
    AllButFar,
    /// The far forest's billboards alone, by the one-pass pipeline, after
    /// the colour pass: they test against the depth the rest left and write
    /// their own.
    FarOnly,
}

/// The draws a pass makes, in order, less those `skip` names
/// (`PBD_TERRAIN_SKIP`): the surface, the foliage, the near trees, the far
/// forest, the clutter and last the columns.
pub(crate) fn terrain_draws(
    which: TerrainDraws,
    skip: &str,
) -> impl Iterator<Item = TerrainDraw> + '_ {
    use TerrainDraw::*;
    [
        (Ground, "ground"),
        (Trees, "trees"),
        (Near, "near"),
        (Far, "far"),
        (Clutter, "clutter"),
        (Column, "column"),
    ]
    .into_iter()
    .filter(move |(draw, _)| match which {
        TerrainDraws::All => true,
        TerrainDraws::AllButFar => *draw != Far,
        TerrainDraws::FarOnly => *draw == Far,
    })
    .filter(move |(_, name)| !skip.contains(name))
    .map(|(draw, _)| draw)
}

/// The terrain's indirect draws that `which` names (`terrain_draws`).
fn draw_terrain<'w>(
    pass: &mut TrackedRenderPass<'w>,
    view: &'w PlanetViewGpu,
    maps: &'w weather_maps::WeatherMapGpu,
    receiver: &'w BindGroup,
    which: TerrainDraws,
) {
    pass.set_bind_group(1, &maps.bind_group, &[]);
    pass.set_bind_group(2, receiver, &[]);
    for draw in terrain_draws(which, terrain_skip()) {
        match draw {
            TerrainDraw::Ground => {
                pass.set_bind_group(0, &view.draw_bind_group, &[]);
                pass.draw_indirect(&view.indirect, 0);
            }
            TerrainDraw::Trees => {
                pass.set_bind_group(0, &view.foliage_bind_group, &[]);
                pass.draw_indirect(&view.indirect, 16);
            }
            // The near trees, one draw per species (`flora-v2` design 10.5).
            TerrainDraw::Near => {
                pass.set_bind_group(0, &view.near_bind_group, &[]);
                for s in 0..NEAR_SPECIES {
                    pass.draw_indirect(&view.indirect, NEAR_ARGS_OFFSET + 16 * s);
                }
            }
            // The far forest's billboards (`intro-cutscene` design 41).
            TerrainDraw::Far => {
                pass.set_bind_group(0, &view.far_bind_group, &[]);
                pass.draw_indirect(&view.indirect, FAR_ARGS_OFFSET);
            }
            TerrainDraw::Clutter => {
                pass.set_bind_group(0, &view.clutter_bind_group, &[]);
                pass.draw_indirect(&view.indirect, 48);
            }
            // The inside of the world, last of the surface's draws: a cave
            // face is only ever seen through a hole in that surface.
            TerrainDraw::Column => {
                pass.set_bind_group(0, &view.column_bind_group, &[]);
                pass.draw_indirect(&view.indirect, 64);
            }
        }
    }
}

/// A pricing instrument (`play-frame-budget`): `PBD_TERRAIN_SKIP=ground,trees,
/// near,far,clutter,column` leaves those draws out of the terrain pass, so a
/// sitting can price each draw's share on the same replay.
fn terrain_skip() -> &'static str {
    static SKIP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SKIP.get_or_init(|| std::env::var("PBD_TERRAIN_SKIP").unwrap_or_default())
}

#[cfg(test)]
mod pipeline_tests {
    use super::*;

    /// `intro-cutscene` design 47: with the depth pass on, the far forest's
    /// billboards are in neither the depth pass nor the colour pass after
    /// it, and are drawn alone by their own one-pass pipeline; the one-pass
    /// terrain still draws everything, in its order.
    #[test]
    fn the_far_forest_is_drawn_in_one_pass_after_the_depth_pass() {
        use TerrainDraw::*;
        assert_eq!(
            terrain_draws(TerrainDraws::AllButFar, "").collect::<Vec<_>>(),
            vec![Ground, Trees, Near, Clutter, Column]
        );
        assert_eq!(
            terrain_draws(TerrainDraws::FarOnly, "").collect::<Vec<_>>(),
            vec![Far]
        );
        assert_eq!(
            terrain_draws(TerrainDraws::All, "").collect::<Vec<_>>(),
            vec![Ground, Trees, Near, Far, Clutter, Column]
        );
        assert!(terrain_draws(TerrainDraws::FarOnly, "far").next().is_none());
        assert_eq!(
            terrain_draws(TerrainDraws::AllButFar, "trees,clutter").collect::<Vec<_>>(),
            vec![Ground, Near, Column]
        );
    }

    #[test]
    fn live_pixel_material_uses_unfiltered_integer_texels() {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        // The pixel atlas is loaded texel by texel and never sampled; the
        // weather maps, in their own group, are filtered on purpose.
        assert!(shader.contains("textureLoad(atlas,"));
        assert!(!shader.contains("textureSample(atlas"));
        assert!(!shader.contains("textureSampleLevel(atlas"));
        assert_eq!(
            draw_layout().entries[3].ty,
            BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: false },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            }
        );
        assert!(
            draw_layout()
                .entries
                .iter()
                .all(|entry| !matches!(entry.ty, BindingType::Sampler(_)))
        );
    }

    #[test]
    fn actual_pipeline_layouts_use_static_offsets_and_correct_storage_access() {
        // Held against the struct each shader declares, as naga lays it out:
        // a vec4 added on one side and not the other is a uniform read at the
        // wrong offsets, which draws wrong rather than failing.
        let rust = PlanetParams::min_size().get() as u32;
        let surface = crate::shader_tests::planet_surface_source();
        for (label, source) in [
            ("planet_surface.wgsl", surface.as_str()),
            (
                "planet_visibility.wgsl",
                include_str!("../../../assets/shaders/planet_visibility.wgsl"),
            ),
        ] {
            assert_eq!(
                rust,
                crate::shader_tests::wgsl_struct_size(label, source, "Params"),
                "the Rust PlanetParams must match {label}'s Params"
            );
        }
        for (layout, read_only_bindings) in [
            // 5 is the voxel sky light, 6 the layer materials, 7 the column
            // centres, 8 the sun's bounce, 9 the lamp bake and 11 the trees' kit: read only, like the
            // cells, the visible list and the column records they are sampled beside.
            (draw_layout(), &[1, 2, 4, 5, 6, 7, 8, 9, 11][..]),
            (compute_layout(), &[1][..]),
        ] {
            for entry in &layout.entries {
                if let BindingType::Buffer {
                    ty,
                    has_dynamic_offset,
                    ..
                } = entry.ty
                {
                    assert!(
                        !has_dynamic_offset,
                        "binding {} is supplied without dynamic offsets",
                        entry.binding
                    );
                    if let BufferBindingType::Storage { read_only } = ty {
                        assert_eq!(
                            read_only,
                            read_only_bindings.contains(&entry.binding),
                            "actual binding {} must agree with its WGSL access mode",
                            entry.binding
                        );
                    }
                }
            }
        }
        assert_eq!(
            draw_layout().entries[1].ty,
            BindingType::Buffer {
                ty: BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(size_of::<GpuCell>() as u64),
            }
        );
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct PlanetComputeLabel;

#[derive(Default)]
struct PlanetComputeNode {
    views: Vec<Entity>,
}

impl render_graph::Node for PlanetComputeNode {
    fn update(&mut self, world: &mut World) {
        self.views = world
            .query_filtered::<Entity, (With<PlanetViewGpu>, With<ExtractedView>)>()
            .iter(world)
            .collect();
    }
    fn run(
        &self,
        _: &mut render_graph::RenderGraphContext,
        ctx: &mut RenderContext,
        world: &World,
    ) -> Result<(), render_graph::NodeRunError> {
        let (Some(planet), Some(pipeline)) = (
            world.get_resource::<PlanetGpu>(),
            world.get_resource::<PlanetPipeline>(),
        ) else {
            return Ok(());
        };
        let cache = world.resource::<PipelineCache>();
        let (Some(clear), Some(compact)) = (
            cache.get_compute_pipeline(pipeline.clear),
            cache.get_compute_pipeline(pipeline.compact),
        ) else {
            return Ok(());
        };
        let diagnostics = ctx.diagnostic_recorder();
        for entity in &self.views {
            let Some(view) = world.get::<PlanetViewGpu>(*entity) else {
                continue;
            };
            let mut pass = ctx
                .command_encoder()
                .begin_compute_pass(&ComputePassDescriptor {
                    label: Some("Cull hex columns and publish complete indirect draw"),
                    ..default()
                });
            let span = diagnostics.pass_span(&mut pass, "planet_cull");
            pass.set_bind_group(0, &view.compute_bind_group, &[]);
            pass.set_pipeline(clear);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(compact);
            pass.dispatch_workgroups(planet.live_slots().div_ceil(128), 1, 1);
            span.end(&mut pass);
            drop(pass);
            // The sun's cascades, from the records this view draws
            // (`sun-shadows`), before the camera's pass reads them.
            shadow::draw_cascades(ctx, world, *entity, clear, compact, planet.live_slots());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// `intro-cutscene` design 36: a gain of one changes nothing, by day no
    /// gain does, and at full night the sky's light takes the whole gain.
    #[test]
    fn the_night_fill_gain_multiplies_only_the_night() {
        for e in [-0.8, -0.05, 0.0, 0.5] {
            assert_eq!(super::night_fill_gain(1.0, e), 1.0);
        }
        assert_eq!(super::night_fill_gain(4.0, 0.5), 1.0);
        assert!((super::night_fill_gain(4.0, -0.8) - 4.0).abs() < 1e-6);
        let dusk = super::night_fill_gain(4.0, -0.05);
        assert!(dusk > 1.0 && dusk < 4.0, "{dusk}");
    }

    #[test]
    fn a_delta_is_used_only_on_its_base() {
        let delta = tier_gpu::Delta {
            base: 7,
            ..Default::default()
        };
        assert!(delta_on_base(Some(&delta), 7, Landing::InPlace).is_some());
        assert!(delta_on_base(Some(&delta), 6, Landing::InPlace).is_none());
        assert!(delta_on_base(Some(&delta), 7, Landing::Dissolve).is_none());
        assert!(delta_on_base(Some(&delta), 0, Landing::AtOnce).is_none());
        assert!(delta_on_base(None, 7, Landing::InPlace).is_none());
    }

    use super::*;

    /// `flora-v2` 13.3: a fade is a moment in time, never a place. A still
    /// camera has nothing to fade; one that moves fades from where it was to
    /// where it is over the fade time and then is whole there; a fast one
    /// fades quicker so the point the trees are decided at keeps up.
    #[test]
    fn the_trees_fade_by_time_and_a_still_camera_is_whole() {
        let eye = Vec3::new(0.0, 4800.0, 0.0);
        let mut fade = TreeFade::new(eye, 0.0);
        for k in 1..60 {
            fade.step(eye, k as f32 / 60.0, 0.5, 5.0);
        }
        assert_eq!(fade.from, fade.to);
        assert_eq!(fade.progress(1.0), 1.0, "still: nothing fading");
        // Walk 2 m over a second and stop: a fade starts there and ends 0.5 s on.
        let moved = eye + Vec3::X * 2.0;
        fade.step(moved, 2.0, 0.5, 5.0);
        assert_eq!(fade.to, moved);
        assert_ne!(fade.from, fade.to);
        assert!((fade.progress(2.25) - 0.5).abs() < 1e-4);
        let mut t = 2.0;
        while t < 2.6 {
            t += 1.0 / 60.0;
            fade.step(moved, t, 0.5, 5.0);
        }
        assert_eq!(
            fade.from, fade.to,
            "the fade ends and the camera stood still"
        );
        assert_eq!(fade.progress(t), 1.0);
        // Flying at 100 m/s the fade shortens to keep within 5 m.
        let mut fast = TreeFade::new(eye, 0.0);
        fast.step(eye + Vec3::X * (100.0 / 60.0), 1.0 / 60.0, 0.5, 5.0);
        fast.step(eye + Vec3::X * (200.0 / 60.0), 2.0 / 60.0, 0.5, 5.0);
        assert!(
            fast.len_s <= 0.05 + 1e-4,
            "fade {} s at 100 m/s",
            fast.len_s
        );
        // A teleport is no fade at all.
        let mut jump = TreeFade::new(eye, 0.0);
        jump.step(eye + Vec3::X * 500.0, 1.0 / 60.0, 0.5, 5.0);
        assert_eq!(jump.from, jump.to);
    }

    /// `baked-light-ease` 7.2 and 7.7: a lamp bake that came with its set's
    /// landing is whole from its first frame (the set before drew the same
    /// light there); any other blends in by the rule, from nothing on the
    /// frame it lands to all of it `BAKE_EASE_S` later.
    #[test]
    fn a_landing_lamp_bake_is_whole_at_once_and_a_relit_one_blends() {
        let ease = pbd_core::light::BAKE_EASE_S;
        assert_eq!(lamp_fade(true, 10.0, 10.0), 1.0, "with its set");
        assert_eq!(lamp_fade(false, 10.0, 10.0), 0.0, "a relight's, landing");
        let half = lamp_fade(false, 10.0, 10.0 + ease * 0.5);
        assert!((half - 0.5).abs() < 1e-6, "{half}");
        assert_eq!(lamp_fade(false, 10.0, 10.0 + ease), 1.0);
        // Never the old half second's linear ramp: a 60 Hz frame is a sliver.
        assert!(lamp_fade(false, 10.0, 10.0 + 1.0 / 60.0) < 0.01);
    }

    /// `baked-light-ease` 7.3: only a dusk or dawn relight of the set drawn
    /// the frame before goes into the other half and blends; an edit, a
    /// landing round a new anchor, or a relight that skipped a version
    /// overwrites the newest half and is whole at once, so a dug face never
    /// fades from the rock's dark.
    #[test]
    fn only_a_dusk_relight_blends_the_light_field() {
        assert_eq!(light_half(0, true, true, true), (1, true), "dusk");
        assert_eq!(light_half(1, true, true, true), (0, true), "dawn");
        assert_eq!(light_half(0, false, true, true), (0, false), "an edit");
        assert_eq!(light_half(1, true, false, true), (1, false), "skipped");
        assert_eq!(light_half(0, true, true, false), (0, false), "moved");
        let ease = pbd_core::light::BAKE_EASE_S;
        assert_eq!(
            light_ease_state(1, true, 5.0, 5.0),
            Vec4::new(0.0, 1.0, 1.0, 0.0),
            "the relight's frame shows the field before it"
        );
        assert_eq!(light_ease_state(1, true, 5.0, 5.0 + ease).x, 1.0);
        assert_eq!(
            light_ease_state(0, false, 5.0, 5.0),
            Vec4::new(1.0, 0.0, 0.0, 0.0),
            "an edit is whole at once"
        );
        // The shader blends the two halves the way this says.
        let shader =
            include_str!("../../../assets/shaders/planet_surface.wgsl").replace("\r\n", "\n");
        for line in [
            format!("const LIGHT_HALF_WORDS: u32 = {LIGHT_HALF_WORDS}u;"),
            "light_ease: vec4<f32>,".to_string(),
            "let newest = min(u32(params.light_ease.y), 1u);".to_string(),
            "if params.light_ease.z > 0.5 && params.light_ease.x < 1.0 {".to_string(),
            "return mix(light_cell(1u - newest, slot, layer), now, params.light_ease.x);"
                .to_string(),
        ] {
            assert!(
                shader.contains(&line),
                "planet_surface.wgsl should carry `{line}`"
            );
        }
        let visibility = include_str!("../../../assets/shaders/planet_visibility.wgsl");
        assert!(
            visibility.contains("light_ease: vec4<f32>,"),
            "the visibility pass reads the same uniform"
        );
    }

    /// The scale readout has to be a measurement, not a remembered number, and
    /// the cheap way to keep it honest is that the dual halves its edge on every
    /// subdivision: measure two low levels, check the halving, and the shipped
    /// level follows without meshing 655,362 cells in a debug test.
    #[test]
    fn measured_tile_width_follows_the_subdivision_law_and_pins_the_shipped_scale() {
        let coarse = tile_widths(&topology::dual_sphere(4)).1;
        let fine = tile_widths(&topology::dual_sphere(5)).1;
        assert!(
            (coarse / fine - 2.).abs() < 0.01,
            "a subdivision must halve the tile: {coarse} m -> {fine} m"
        );

        // The planet/scale capability quotes the equal-area hexagon instead of
        // measuring. The two have to agree or one of them is describing a
        // different planet.
        let cells = 10. * 4_f32.powi(5) + 2.;
        let area = 4. * std::f32::consts::PI * planet_radius() * planet_radius() / cells;
        let equal_area = (area / (3_f32.sqrt() / 2.)).sqrt();
        assert!(
            (fine / equal_area - 1.).abs() < 0.02,
            "measured {fine} m vs equal-area {equal_area} m"
        );

        // What the shipped base configuration actually is, measured AT that
        // level rather than extrapolated to it: the number the startup log
        // prints. The finest tier is pinned by the lattice's own test, since
        // it is never a whole sphere.
        let shipped = tile_widths(&topology::dual_sphere(lod::base_level() as u32)).1;
        assert!(
            (shipped - lod::tile_width_m(lod::base_level())).abs() < 0.05,
            "shipped base tile width {shipped} m at L{} on r={} m",
            lod::base_level(),
            planet_radius()
        );
        let extrapolated = fine / 2_f32.powi(lod::base_level() as i32 - 5);
        assert!(
            (extrapolated / shipped - 1.).abs() < 0.002,
            "extrapolated {extrapolated} m vs measured {shipped} m"
        );
        assert!(shipped > crate::walking::EYE_HEIGHT * 10.);
        // And the finest tier is the one the walker's eye is measured against.
        assert!(lod::tile_width_m(lod::finest_level()) < crate::walking::EYE_HEIGHT * 2.);
    }

    /// How a fine set's version lands on the GPU (`two-set-dissolve`): one
    /// that keeps the partition (an edit, a relight) goes over the current
    /// half and leaves a running dissolve alone; one that moves it dissolves
    /// from the other half, except the first after startup or a change of
    /// generator. The two halves follow the base, four regions each, and never
    /// overlap.
    #[test]
    fn a_landing_dissolves_from_the_half_it_leaves() {
        assert_eq!(landing(false, false), Landing::InPlace);
        assert_eq!(landing(false, true), Landing::InPlace);
        assert_eq!(landing(true, true), Landing::AtOnce);
        assert_eq!(landing(true, false), Landing::Dissolve);
        let base = 163_842;
        let cap = u64::from(lod::FINE_CAPACITY);
        assert_eq!(fine_region(base, 0, 0), u64::from(base));
        assert_eq!(fine_region(base, 0, 3), u64::from(base) + 3 * cap);
        assert_eq!(fine_region(base, 1, 0), u64::from(base) + 4 * cap);
        assert_eq!(
            fine_region(base, 1, 3) + cap,
            u64::from(base + 2 * FINE_REGIONS * lod::FINE_CAPACITY),
            "the last region ends where the buffer does"
        );
    }

    /// A load that switches the generator puts a new planet in place of the
    /// old in one step (`bigger-biomes` decision 8): every resource the
    /// systems take as given is still there, the base and the fine set are
    /// marked new so the render world uploads both, the lamps stay as the
    /// clock has them, and the planet is the one a launch would have built.
    /// The switch itself is global, so it is tested in its own process
    /// (`tests/generator_switch.rs`); this rebuilds on the version in hand.
    #[test]
    fn a_rebuilt_planet_replaces_the_old_one_in_one_step() {
        let near = Vec3::new(0.3, 0.8, 0.5).normalize();
        let columns = crate::config::ColumnSettings::default();
        let scatter = crate::config::ScatterSettings::default();
        let mut save = crate::saves::WorldSave::memory_only();
        // What the terrain reads (the towns' ground, the roads' marks and
        // clearance) stays as it is through both builds: another test
        // installing between them would make them differ.
        let _ground = pbd_core::settlement::ground::hold();
        let launch = build_planet(near, &columns, &scatter, &save.edits, lod::build_threads());
        // One hole dug in the opened world, at the top of the first column
        // the launch built: the rebuilt planet must carry it.
        let (key, top) = launch
            .fine
            .finest_records()
            .iter()
            .enumerate()
            .find_map(|(record, cell)| {
                let top = launch.fine.columns.column(record)?.surface()?;
                Some((cell.key(), top))
            })
            .expect("the launch's fine set has columns");
        save.edits.set(pbd_core::edits::Edit {
            cell: key,
            layer: top as u16,
            material: pbd_core::terrain::Material::Air,
        });
        // What a launch of the dug world builds: the base reads the save's
        // edits too, so the hole is in it, and the rebuild must match that,
        // not the undug launch.
        let relaunch = build_planet(near, &columns, &scatter, &save.edits, lod::build_threads());
        let mut world = World::new();
        world.insert_resource(columns);
        world.insert_resource(scatter);
        world.insert_resource(save);
        world.insert_resource(lod::DuskLamps { lit: true });
        world.init_resource::<lod::LodRefresh>();
        world.insert_resource(PlanetBase {
            cells: launch.base.clone(),
            generation: 1,
        });
        world.insert_resource(lod::PlanetFine {
            set: launch.fine.clone(),
            version: 7,
        });

        rebuild_planet(&mut world, near);

        let base = world.resource::<PlanetBase>();
        assert_eq!(base.generation, 2, "the render world must see a new base");
        assert!(
            bytemuck::cast_slice::<GpuCell, u8>(&base.cells)
                == bytemuck::cast_slice::<GpuCell, u8>(&relaunch.base),
            "the rebuild is the base a launch of the dug world builds"
        );
        let fine = world.resource::<lod::PlanetFine>();
        assert_eq!(fine.version, 8, "the render world must see a new fine set");
        assert!(
            fine.set.columns.dusk(),
            "the lamps stay lit across a rebuild"
        );
        assert_eq!(
            fine.set.levels.iter().map(|l| l.len()).collect::<Vec<_>>(),
            launch
                .fine
                .levels
                .iter()
                .map(|l| l.len())
                .collect::<Vec<_>>(),
            "the fine set is the one a launch round the same place builds"
        );
        let dug = fine
            .set
            .finest_records()
            .iter()
            .position(|cell| cell.key() == key)
            .and_then(|record| fine.set.columns.column(record))
            .expect("the dug cell is in the rebuilt set");
        assert_eq!(
            dug.material(top),
            pbd_core::terrain::Material::Air,
            "the rebuilt planet carries the opened world's edits"
        );
        assert!(world.contains_resource::<PlanetContact>());
        assert!(world.resource::<lod::LodRefresh>().in_flight_s().is_none());
    }
}

/// The finest set round `anchor` and a contact serving it, with no edits:
/// the ground an app test outside this crate stands on (the desktop
/// binary's showcase test, `step-videos` 5.1). Not for the game, which
/// builds its sets on the loading thread.
#[doc(hidden)]
pub fn test_ground(anchor: Vec3) -> (PlanetFine, PlanetContact) {
    test_ground_with(anchor, &pbd_core::edits::Edits::new())
}

/// [`test_ground`] with `edits` in its columns.
#[doc(hidden)]
pub fn test_ground_with(
    anchor: Vec3,
    edits: &pbd_core::edits::Edits,
) -> (PlanetFine, PlanetContact) {
    let set = Arc::new(lod::generate_fine_live(
        anchor,
        lod::band_m(),
        lod::REGEN_DISTANCE_M,
        &crate::config::ColumnSettings::default(),
        edits,
        4,
        None,
        0.0,
    ));
    let cells = topology::dual_sphere(5);
    let mut contact = PlanetContact::new(Arc::new(lod::base_records(&cells)), &cells);
    contact.set_fine(&set);
    (PlanetFine { set, version: 1 }, contact)
}

/// A pricing instrument (`play-frame-budget`), not a setting:
/// `PBD_TERRAIN_OFF=flat,shadow,cloud,bounce,lamp,night,texture,season,fog,wet` compiles those parts
/// out of the terrain's fragment shader, so a sitting can price each by what
/// it saves on the same view. `flat` returns a grey after the cut-out test:
/// what is left is the vertex shader, the raster and the depth test.
fn terrain_off_defs() -> Vec<bevy::shader::ShaderDefVal> {
    let off = std::env::var("PBD_TERRAIN_OFF").unwrap_or_default();
    off.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("TERRAIN_OFF_{}", p.to_uppercase()).into())
        .collect()
}

/// The sky's light on level ground under a clear sky and under a full deck,
/// at nine heights of the sun over it (`FAR_SKY_E`), rgb (`intro-cutscene`
/// design 58): the terrain's `sh_irradiance` on a cap, for the far sphere,
/// which is lit as the ground under it is. Clear first, then the deck.
pub fn far_sky_fill() -> [Vec4; 18] {
    std::array::from_fn(|i| {
        let (half, k) = (i / 9, i % 9);
        let e = FAR_SKY_E.0 + (FAR_SKY_E.1 - FAR_SKY_E.0) * k as f32 / 8.0;
        let pair = sky_sh_pair(e);
        let c: [[f32; 3]; 9] = std::array::from_fn(|j| pair[half * 9 + j].truncate().to_array());
        Vec3::from_array(pbd_core::sky_light::sh_irradiance(&c, [0.0, 1.0, 0.0]))
            .max(Vec3::ZERO)
            .extend(e)
    })
}

/// The sun heights [`far_sky_fill`] is taken at, its first and its last
/// (sines; `far_body.wgsl`'s `FAR_SKY_E`).
pub const FAR_SKY_E: (f32, f32) = (-0.25, 1.0);
