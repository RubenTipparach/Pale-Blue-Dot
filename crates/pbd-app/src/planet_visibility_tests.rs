//! Executes the shipped visibility shader against synthetic geometry. Readback
//! belongs only to this test harness; terrain authority never depends on it.

use super::*;
use bevy::{
    math::DVec3,
    math::UVec4,
    render::{
        renderer::initialize_renderer,
        settings::{WgpuSettings, WgpuSettingsPriority},
    },
};
use std::time::Duration;

const RADIUS: f32 = 10_000.;
/// Five indirect draws of four words each: terrain, foliage, water, clutter and
/// the column tier.
const ARG_WORDS: usize = 20;
const ARG_BYTES: u64 = ARG_WORDS as u64 * 4;

struct VisibilityGpu {
    device: RenderDevice,
    queue: RenderQueue,
    layout: BindGroupLayout,
    clear: ComputePipeline,
    compact: ComputePipeline,
}

#[derive(Debug, PartialEq, Eq)]
struct VisibleCells {
    terrain: Vec<u32>,
    foliage: Vec<u32>,
    /// Water sheets listed; the synthetic columns sit above the sea, so it
    /// is zero for them and only the real-record test sees any.
    water: u32,
    /// Cells listed as growing ground clutter.
    clutter: Vec<u32>,
    /// Cells listed as having a voxel column whose inside is drawn.
    column: Vec<u32>,
}

impl VisibilityGpu {
    fn new() -> Self {
        let settings = WgpuSettings {
            priority: WgpuSettingsPriority::Compatibility,
            ..default()
        };
        let resources = bevy::tasks::block_on(initialize_renderer(
            settings.backends.unwrap(),
            None,
            &settings,
        ));
        let device = resources.0;
        let queue = resources.1;
        eprintln!(
            "Visibility regression GPU: {} ({:?})",
            resources.2.name, resources.2.backend
        );
        // Use the production Rust layout and the actual WGSL asset together.
        let layout = device
            .create_bind_group_layout("visibility regression layout", &compute_layout().entries);
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("visibility regression pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("actual planet_visibility.wgsl"),
            source: ShaderSource::Wgsl(
                include_str!("../../../assets/shaders/planet_visibility.wgsl").into(),
            ),
        });
        let pipeline = |entry_point| {
            device.create_compute_pipeline(&RawComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry_point),
                compilation_options: default(),
                cache: None,
            })
        };
        let clear = pipeline("clear_indirect");
        let compact = pipeline("compact_visible");
        Self {
            device,
            queue,
            layout,
            clear,
            compact,
        }
    }

    fn run(&self, cells: &[GpuCell], params: PlanetParams) -> VisibleCells {
        // The terrain and foliage lists hold two entries a cell while a landing
        // cross-fades (`detail-fade`), and the pass refuses smaller ones.
        self.run_with_capacities(cells, params, [2 * cells.len(); 2])
    }

    fn run_with_capacities(
        &self,
        cells: &[GpuCell],
        params: PlanetParams,
        capacities: [usize; 2],
    ) -> VisibleCells {
        assert!(!cells.is_empty(), "storage binding needs at least one cell");
        let mut uniform = UniformBuffer::from(params);
        uniform.write_buffer(&self.device, &self.queue);
        let cell_buffer = self.device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("synthetic planet columns"),
            contents: bytemuck::cast_slice(cells),
            usage: BufferUsages::STORAGE,
        });
        let output = |label, words| {
            self.device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(&vec![u32::MAX; words]),
                usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
            })
        };
        let terrain = output("terrain visibility under test", capacities[0]);
        let foliage = output("foliage visibility under test", capacities[1]);
        // The water list is bound and cleared like the others; these synthetic
        // columns sit above sea level, so it stays empty and its count is
        // asserted to be zero.
        let water = output("water visibility under test", capacities[0]);
        let clutter = output("clutter visibility under test", capacities[0]);
        let column = output("column tier visibility under test", capacities[0]);
        // All thirteen draws are bound (the near trees' eight after the five);
        // the first five are read back.
        let args = output(
            "indirect arguments under test",
            (crate::planet::INDIRECT_BYTES / 4) as usize,
        );
        // The near trees' list (`flora-v2` design 10.5): bound, not read here.
        let near = output(
            "near tree visibility under test",
            (crate::planet::NEAR_LIST_BYTES / 4) as usize,
        );
        // The far forest's billboards (`intro-cutscene` design 41): bound,
        // not read here.
        let far = output("far forest under test", 1024);
        let bind_group = self.device.create_bind_group(
            "visibility regression inputs",
            &self.layout,
            &BindGroupEntries::sequential((
                &uniform,
                cell_buffer.as_entire_binding(),
                terrain.as_entire_binding(),
                args.as_entire_binding(),
                foliage.as_entire_binding(),
                water.as_entire_binding(),
                clutter.as_entire_binding(),
                column.as_entire_binding(),
                near.as_entire_binding(),
                far.as_entire_binding(),
            )),
        );
        let list_bytes = capacities.map(|count| (count * size_of::<u32>()) as u64);
        let readback = self.device.create_buffer(&BufferDescriptor {
            label: Some("test-only visibility readback"),
            size: ARG_BYTES + list_bytes[0] + list_bytes[1] + 2 * list_bytes[0],
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_bind_group(0, &*bind_group, &[]);
            pass.set_pipeline(&self.clear);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(&self.compact);
            // Deliberately launch beyond both count and array length to test
            // the tail guards, including a completely spare workgroup.
            pass.dispatch_workgroups((cells.len() as u32).div_ceil(128) + 1, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&args, 0, &readback, 0, ARG_BYTES);
        encoder.copy_buffer_to_buffer(&terrain, 0, &readback, ARG_BYTES, list_bytes[0]);
        encoder.copy_buffer_to_buffer(
            &foliage,
            0,
            &readback,
            ARG_BYTES + list_bytes[0],
            list_bytes[1],
        );
        encoder.copy_buffer_to_buffer(
            &clutter,
            0,
            &readback,
            ARG_BYTES + list_bytes[0] + list_bytes[1],
            list_bytes[0],
        );
        encoder.copy_buffer_to_buffer(
            &column,
            0,
            &readback,
            ARG_BYTES + 2 * list_bytes[0] + list_bytes[1],
            list_bytes[0],
        );
        let submitted = self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        let slice = readback.slice(..);
        slice.map_async(MapMode::Read, move |result| sender.send(result).unwrap());
        self.device
            .poll(PollType::Wait {
                submission_index: Some(submitted),
                timeout: Some(Duration::from_secs(30)),
            })
            .expect("visibility compute must finish");
        receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("readback callback must run")
            .expect("visibility readback must map");
        let mapped = slice.get_mapped_range();
        let words: &[u32] = bytemuck::cast_slice(&mapped);
        // The five draws' fixed arguments, read off the live shader. The clutter
        // and column rows are the ones that would drift: their vertex counts and
        // first vertices are arithmetic written out in two places, so this is
        // where the shader and `planet.rs` are held together.
        assert_eq!([words[0], words[2], words[3]], [60, 0, 0]);
        assert_eq!(
            [words[4], words[6], words[7]],
            [crate::planet::foliage_vertices(), 60, 0]
        );
        assert_eq!([words[8], words[10], words[11]], [18, 0, 0]);
        assert_eq!(
            [words[12], words[14], words[15]],
            [
                crate::planet::clutter_vertices(),
                crate::planet::clutter_first_vertex(),
                0
            ]
        );
        assert_eq!(
            [words[16], words[18], words[19]],
            [
                crate::planet::column_vertices(),
                crate::planet::column_first_vertex(),
                0
            ]
        );
        let collect = |start: usize, count: u32, capacity: usize| {
            assert!(count as usize <= capacity, "draw exceeds ID capacity");
            let mut ids = words[start..start + count as usize].to_vec();
            // An entry is a cell index with the partition it is drawn for in
            // its top two bits (`detail-fade`).
            assert!(
                ids.iter()
                    .all(|id| ((*id & PART_MASK) as usize) < cells.len())
            );
            ids.sort_unstable();
            assert!(ids.windows(2).all(|pair| pair[0] != pair[1]));
            // The shader must never publish IDs after the indirect draw count.
            assert!(
                words[start + count as usize..start + capacity]
                    .iter()
                    .all(|word| *word == u32::MAX)
            );
            ids
        };
        VisibleCells {
            terrain: collect(ARG_WORDS, words[1], capacities[0]),
            foliage: collect(ARG_WORDS + capacities[0], words[5], capacities[1]),
            water: words[9],
            clutter: collect(
                ARG_WORDS + capacities[0] + capacities[1],
                words[13],
                capacities[0],
            ),
            column: collect(
                ARG_WORDS + 2 * capacities[0] + capacities[1],
                words[17],
                capacities[0],
            ),
        }
    }
}

/// Radial corners represent the real storage format; unused pentagon data is
/// intentionally absurd so reading the sixth slot affects visibility.
fn column(position: Vec3, degree: u32, width: f32, wall_depth: f32) -> GpuCell {
    let axis = position.normalize();
    let height = position.length() - RADIUS;
    let mut corners = [[0., 0., -1., -100_000.]; 6];
    for (index, corner) in corners.iter_mut().take(degree as usize).enumerate() {
        let angle = std::f32::consts::PI + std::f32::consts::TAU * index as f32 / degree as f32;
        let ray = (position + Vec3::new(angle.cos(), angle.sin(), 0.) * width).normalize();
        *corner = ray.extend(height - wall_depth).to_array();
    }
    // A synthetic column is a finest-level cell that owns itself, so the
    // partition rule keeps every one of them and the tests below exercise the
    // horizon, frustum and foliage decisions on their own.
    GpuCell {
        direction_height: axis.extend(height).to_array(),
        corners,
        metadata: [degree | (TEST_FINEST_LEVEL << 8), 5, 65_535, 0],
        owner_a: axis.extend(height).to_array(),
        owner_b: axis.extend(height).to_array(),
        floors: [height; 4],
        spare: [0; 4],
    }
}

/// The base level the synthetic params declare; the finest is four above it.
const TEST_BASE_LEVEL: u32 = 0;
/// The partition marks in a list entry's top bits (`planet_visibility.wgsl`).
const PART_MASK: u32 = 0x3fff_ffff;
const PART_NEW: u32 = 1 << 30;
const PART_OLD: u32 = 2 << 30;
const TEST_FINEST_LEVEL: u32 = TEST_BASE_LEVEL + 4;

fn params(count: usize, camera_height: f32, half_width: f32) -> PlanetParams {
    let camera = Vec3::new(0., 0., RADIUS + camera_height);
    PlanetParams {
        clip_from_body: Mat4::orthographic_rh(
            -half_width,
            half_width,
            -half_width,
            half_width,
            10.,
            3000.,
        ) * Mat4::look_at_rh(camera, Vec3::Z * RADIUS, Vec3::Y),
        camera: camera.extend(1.),
        sun: Vec3::new(0.3, 0.6, 0.7).normalize().extend(1.),
        settings: Vec4::new(RADIUS, count as f32, 0., 2300.),
        water_absorption: Vec3::new(0.6, 0.2, 0.1).extend(RADIUS - 0.5),
        water_deep: Vec3::new(0.02, 0.10, 0.22).extend(0.),
        weather: Vec4::ZERO,
        rain: [Vec4::ZERO; 6],
        // Every slot is in the base, so all of them are live; the bands are
        // wider than the sphere, so every owner is fine and nothing is covered.
        lod_offsets: UVec4::new(count as u32, 1, 0, 0),
        lod_counts: UVec4::ZERO,
        lod: Vec3::Z.extend(TEST_BASE_LEVEL as f32),
        bands: Vec4::splat(-2.),
        // Clutter OFF: a reach of zero. The fixtures below were written to
        // measure foliage and the partition, and a second rule firing inside
        // them would make a failure ambiguous. `clutter_params` turns it on.
        clutter: Vec4::new(0., 15., 18., 0.55),
        clutter_chance: Vec4::new(0.8, 0.12, 0.10, 0.05),
        clutter_size: Vec4::new(0.55, 0.085, 0.16, 0.34),
        clutter_more: Vec4::new(0.32, 0.14, 0.38, 0.),
        // The column tier OFF, for the same reason the clutter is: a fixture
        // written to measure the horizon and the partition should not have a
        // second rule firing inside it. `column_params` turns it on.
        column: Vec4::new(0., 0.45, 10., -2.),
        ground: Vec4::new(
            pbd_core::column::SOD_DEPTH_M,
            pbd_core::column::SOIL_DEPTH_M,
            13.,
            0.,
        ),
        tilesets: [UVec4::splat(4), UVec4::splat(4)],
        // No cross-fade running (`detail-fade`): the previous partition is the
        // current one and the progress is complete.
        fade: Vec4::new(0., 1., 0., 0.),
        lod_prev: Vec3::Z.extend(TEST_BASE_LEVEL as f32),
        bands_prev: Vec4::splat(-2.),
        // No old set in the other half (`two-set-dissolve`).
        lod_counts_prev: UVec4::ZERO,
        lod_spare: Vec4::ZERO,
        // No cross-fade rings (`distance-lod-fade`): each ring's inner edge is
        // its band's own edge, and the records are measured from the centre.
        anchor: Vec3::Z.extend(0.),
        bands_in: Vec4::splat(-2.),
        bands_prev_in: Vec4::splat(-2.),
        light: Vec4::ZERO,
        sky_sh: [Vec4::ZERO; 18],
        wet: Vec4::ZERO,
        lamps: [Vec4::ZERO; super::NEAR_LAMPS],
        reflect: Vec4::ZERO,
        lamp_bake: Vec4::ZERO,
        ssr_clip: Mat4::IDENTITY,
        ssr_eye: Vec4::ZERO,
        rain_near: Vec4::ZERO,
        light_ease: Vec4::new(1.0, 0.0, 0.0, 0.0),
        // `flora-v2`: no mushrooms or ferns, so the clutter fixture's cells
        // are the ones its older pieces roll.
        flora: Vec4::ZERO,
        flora_more: Vec4::ZERO,
        flora_biome: [Vec4::ZERO; 8],
        tuft_ramps: [UVec4::ZERO; 8],
        plant_means: [UVec4::ZERO; 8],
        tree_mix: crate::planet::flora_world_tables(&pbd_core::flora_kit::Roster::TENEBRIS).0,
        flora_world: crate::planet::flora_world_tables(&pbd_core::flora_kit::Roster::TENEBRIS).1,
        flora_fall: Vec4::ZERO,
        tree_fade: [Vec4::ZERO; 2],
        night: Vec4::ZERO,
        night_lights: [Vec4::ZERO; 2 * crate::night_lights::MAX_FAR_LIGHTS],
        felled: [UVec4::ZERO; crate::trees_taken::FELLED / 4],
        picked: [UVec4::ZERO; crate::trees_taken::PICKED / 4],
        clutter_taken: [UVec4::ZERO; crate::clutter::TAKEN_CELLS / 2],
        shake: UVec4::ZERO,
        carried: [Vec4::ZERO; 2 * crate::carried_light::MAX_CARRIED_LIGHTS],
        sun_tint: Vec4::ONE,
        moons: [Vec4::ZERO; 4],
        canopy: [Vec4::ZERO; 8],
        canopy_more: [Vec4::ZERO; 3],
    }
}

fn expect(
    gpu: &VisibilityGpu,
    cells: &[GpuCell],
    params: PlanetParams,
    terrain: &[u32],
    foliage: &[u32],
) {
    assert_eq!(
        gpu.run(cells, params),
        VisibleCells {
            terrain: terrain.to_vec(),
            foliage: foliage.to_vec(),
            water: 0,
            clutter: Vec::new(),
            column: Vec::new(),
        }
    );
}

#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib actual_gpu_visibility -- --ignored --nocapture"]
fn actual_gpu_visibility_preserves_geometry_and_selects_foliage() {
    let gpu = VisibilityGpu::new();

    let at = |x, y, z, degree, width, wall| column(Vec3::new(x, y, z), degree, width, wall);
    let cells = [
        at(0., 0., RADIUS, 6, 2., 0.),
        at(14., 0., RADIUS, 6, 5., 0.), // Centre outside, hex corner inside.
        at(-14., 0., RADIUS, 6, 5., 0.),
        at(0., 14., RADIUS, 6, 6., 0.),
        at(0., -14., RADIUS, 6, 6., 0.),
        at(14., 0., RADIUS, 5, 5., 0.), // Pentagon crossing the right plane.
        at(0., 0., RADIUS + 94., 6, 2., 15.), // Only the wall crosses near.
        at(40., 0., RADIUS, 5, 2., 0.), // Sixth corner must not enlarge bounds.
        at(-40., 0., RADIUS, 6, 2., 0.),
        at(0., 40., RADIUS, 6, 2., 0.),
        at(0., -40., RADIUS, 6, 2., 0.),
        at(0., 0., RADIUS + 120., 6, 2., 0.), // Entirely behind near plane.
        at(0., 0., RADIUS + 100., 6, 2., 0.), // At camera, outside near plane.
    ];
    expect(
        &gpu,
        &cells,
        params(cells.len(), 100., 10.),
        &[0, 1, 2, 3, 4, 5, 6],
        &[],
    );

    // Far-plane and horizon rejection use physically positive surface heights.
    let cells = [
        at(0., 0., RADIUS, 6, 2., 0.),
        at(0., 0., -RADIUS, 6, 2., 0.),
    ];
    let mut wide = params(2, 100., 30_000.);
    wide.clip_from_body = Mat4::orthographic_rh(-30_000., 30_000., -30_000., 30_000., 10., 40_000.)
        * Mat4::look_at_rh(wide.camera.truncate(), Vec3::Z * RADIUS, Vec3::Y);
    expect(&gpu, &cells, wide, &[0], &[]);
    expect(&gpu, &cells, params(2, 3100., 30_000.), &[], &[]);

    // Match the desktop camera's infinite reverse-Z perspective convention.
    // The distant surface lies beyond the finite fixture's 3000 m far plane;
    // the degenerate infinite far plane must still keep it. A side column and
    // a column entirely inside the 10 m near distance must both be rejected.
    let cells = [
        at(0., 0., RADIUS, 6, 2., 0.),         // Surface 5000 m away.
        at(6000., 0., RADIUS, 6, 2., 0.),      // Outside the 90-degree view.
        at(0., 0., RADIUS + 4995., 6, 2., 0.), // Only 5 m away.
        at(0., 0., RADIUS + 4900., 5, 2., 0.), // Visible foreground.
    ];
    let mut reverse = params(cells.len(), 5000., 10.);
    reverse.clip_from_body =
        Mat4::perspective_infinite_reverse_rh(std::f32::consts::FRAC_PI_2, 1., 10.)
            * Mat4::look_at_rh(reverse.camera.truncate(), Vec3::Z * RADIUS, Vec3::Y);
    expect(&gpu, &cells, reverse, &[0, 3], &[]);

    // Eligibility fixtures, on the real predicate rather than a Rust twin of
    // it. The four seeds roll 60, 226, 0 and 28 out of 256, which straddle the
    // reference's per-biome rates (jungle 115, swamp 34, fields 13, tundra 2),
    // so each pair pins one rule: that a biome uses ITS rate, that the pine is
    // the one tree on a non-grass top, that snow alone is not a pine, and that
    // a grass rate over rock grows nothing.
    const JUNGLE: u32 = 3 | 4 << 8;
    const FIELDS: u32 = 2 | 2 << 8;
    const SWAMP: u32 = 7 | 5 << 8;
    const TUNDRA: u32 = 6 | 7 << 8;
    const PEAK: u32 = 6 | 6 << 8;
    const ROCK: u32 = 5 | 2 << 8;
    let mut cells: Vec<_> = [
        (JUNGLE, 1),  // roll 60 under jungle's 115: a tree
        (JUNGLE, 0),  // roll 226 over it: none
        (FIELDS, 15), // roll 0 under fields' 13: a tree
        (FIELDS, 7),  // roll 28 over it, though under jungle's rate: none
        (SWAMP, 7),   // roll 28 under the groves' 34: a tree
        (SWAMP, 1),   // roll 60 over it: none
        (TUNDRA, 15), // roll 0 under the pines' 2: a tree on snow
        (TUNDRA, 7),  // roll 28 over it: none
        (PEAK, 15),   // the same snow on a peak, which grows nothing
        (ROCK, 15),   // a fields rate over rock, which is not a top a tree takes
    ]
    .into_iter()
    .map(|(surface, seed)| {
        let mut cell = at(0., 0., RADIUS + 500., 6, 2., 0.);
        cell.metadata[1] = surface;
        cell.metadata[3] = seed;
        // A finest cell stands its own tree (`distance-lod-fade`).
        cell.spare[0] = seed;
        cell
    })
    .collect();
    for height in [201., 200., 199.] {
        let mut cell = at(0., 0., RADIUS + height, 5, 2., 0.);
        cell.metadata[1] = JUNGLE;
        cell.metadata[3] = 1;
        cell.spare[0] = 1;
        cells.push(cell);
    }
    expect(
        &gpu,
        &cells,
        params(cells.len(), 2500., 10.),
        &(0..13).collect::<Vec<_>>(),
        &[0, 2, 4, 6, 10],
    );
    let mut disabled = params(cells.len(), 2500., 10.);
    disabled.settings.w = 0.;
    expect(&gpu, &cells, disabled, &(0..13).collect::<Vec<_>>(), &[]);

    // A crown may intersect the view while its cap is outside. The independent
    // foliage list keeps it; a distant or ineligible column gets no tree margin.
    // The largest rescaled tree fits inside 15 m of its base, so a trunk at
    // 20 m (cap corners at 18 to 22, outside the 10 m half-width) is kept by
    // its crown alone.
    let mut tree = at(20., 0., RADIUS, 6, 2., 0.);
    tree.metadata[1] = JUNGLE;
    tree.metadata[3] = 1;
    tree.spare[0] = 1;
    let rock = at(20., 0., RADIUS, 6, 2., 0.);
    let cells = [tree, rock];
    expect(&gpu, &cells, params(2, 100., 10.), &[], &[0]);
    expect(&gpu, &cells, params(2, 2500., 10.), &[], &[]);

    // Exercise atomic compaction across workgroups and both bounds checks.
    let cells = vec![at(0., 0., RADIUS, 6, 2., 0.); 129];
    let expected: Vec<u32> = (0..129).collect();
    expect(&gpu, &cells, params(cells.len(), 100., 10.), &expected, &[]);
    expect(&gpu, &cells, params(cells.len() + 128, 100., 10.), &[], &[]);
    expect(&gpu, &cells, params(1, 100., 10.), &[0], &[]);
    expect(&gpu, &cells, params(0, 100., 10.), &[], &[]);
    for capacities in [[1, cells.len()], [cells.len(), 1]] {
        assert_eq!(
            gpu.run_with_capacities(&cells, params(cells.len(), 100., 10.), capacities),
            VisibleCells {
                terrain: vec![],
                foliage: vec![],
                water: 0,
                clutter: vec![],
                column: vec![],
            },
            "either undersized output must suppress the complete generation",
        );
    }

    // Move the body and camera together, through the same preparation helper
    // used by rendering. The GPU must make identical visibility decisions.
    let cells = [
        at(0., 0., RADIUS, 6, 2., 0.),
        at(14., 0., RADIUS, 5, 5., 0.),
        at(40., 0., RADIUS, 6, 2., 0.),
        tree,
    ];
    let origin = gpu.run(&cells, params(cells.len(), 100., 10.));
    let offset = DVec3::new(1_000_000., -2_000_000., 3_000_000.);
    let camera = GlobalTransform::from(Transform::from_translation(
        (offset + DVec3::new(0., 0., f64::from(RADIUS + 100.))).as_vec3(),
    ));
    let projection = Mat4::orthographic_rh(-10., 10., -10., 10., 10., 3000.);
    let frame = PlanetRenderFrame {
        center: offset,
        origin: DVec3::ZERO,
    };
    for override_clip in [None, Some(projection * camera.to_matrix().inverse())] {
        let (position, clip) = frame.camera_and_clip(&camera, projection, override_clip);
        assert_eq!(position, Vec3::new(0., 0., RADIUS + 100.));
        let mut translated = params(cells.len(), 100., 10.);
        translated.camera = position.extend(1.);
        translated.clip_from_body = clip;
        assert_eq!(gpu.run(&cells, translated), origin);
    }
}

/// The partition on the real records: the base and the fine set around one
/// anchor, packed as `upload_planet` packs them, with a 12 m eye at the anchor
/// looking along the ground through a 90-degree perspective. Every listed
/// tile must be at the level its band says, so no coarse cap can poke up
/// through fine ground and no band is left empty.
#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib partition -- --ignored --nocapture"]
fn the_partition_lists_each_tile_at_its_bands_level_on_the_real_records() {
    let gpu = VisibilityGpu::new();
    let anchor = Vec3::new(0.8776, 0.4794, 0.0).normalize();
    let base = lod::base_records(&topology::dual_sphere(lod::base_level() as u32));
    let fine = lod::generate_fine(
        anchor,
        &crate::config::ColumnSettings::default(),
        &pbd_core::edits::Edits::new(),
    );
    let capacity = fine.levels.iter().map(|l| l.len()).max().unwrap();
    let blank = GpuCell {
        direction_height: [0.; 4],
        corners: [[0.; 4]; 6],
        metadata: [0; 4],
        owner_a: [0.; 4],
        owner_b: [0.; 4],
        floors: [0.; 4],
        spare: [0; 4],
    };
    let mut records = base.clone();
    for level in &fine.levels {
        records.extend_from_slice(level);
        records.extend(std::iter::repeat_n(blank, capacity - level.len()));
    }
    let slots = records.len();
    let tangent = Vec3::Y.cross(anchor).normalize();
    let lod_params = lod::LodParams::of(&fine);
    // The seam eye: 12 m up, along the ground, where the horizon is about
    // 340 m out so the base is below it. Then 3,000 m up looking down, where
    // every band is in view.
    let eyes = [
        (
            anchor * (terrain_radius(anchor) + 12.),
            tangent * 600. - anchor * 12.,
            anchor,
        ),
        (anchor * (terrain_radius(anchor) + 3000.), -anchor, Vec3::Y),
    ];
    let mut per_level = [0usize; 5];
    for (eye, (camera, look, up)) in eyes.into_iter().enumerate() {
        let mut params = params(slots, 0., 0.);
        params.camera = camera.extend(1.);
        params.clip_from_body =
            Mat4::perspective_infinite_reverse_rh(std::f32::consts::FRAC_PI_2, 1.6, 0.1)
                * Mat4::look_at_rh(camera, camera + look, up);
        params.settings = Vec4::new(planet_radius(), slots as f32, 0., lod::band_m()[3]);
        params.water_absorption.w = planet_radius() - 0.5;
        params.lod_offsets = UVec4::new(base.len() as u32, capacity as u32, 0, 0);
        params.lod_counts = UVec4::from_array(fine.levels.each_ref().map(|l| l.len() as u32));
        params.lod = anchor.extend(lod::base_level() as f32);
        params.bands = lod_params.bands;
        let listed = gpu.run_with_capacities(&records, params, [2 * slots; 2]);
        assert!(!listed.terrain.is_empty());
        per_level = [0usize; 5];
        for &id in &listed.terrain {
            let cell = &records[id as usize];
            let level = cell.metadata[0] >> 8;
            let direction = Vec3::from_slice(&cell.direction_height[..3]);
            let distance_m = direction.dot(anchor).clamp(-1., 1.).acos() * planet_radius();
            // A tile is never listed inside the band of the next finer level,
            // and a fine tile is never listed outside its own band, give or take
            // the coarser cell it is partitioned by.
            let slack = lod::tile_width_m(level.max(8) as u8 - 1);
            let k = level as usize - lod::base_level() as usize;
            if level < lod::finest_level() as u32 {
                assert!(
                    distance_m + slack >= lod::band_m()[k],
                    "level {level} tile listed {distance_m:.0} m from the player, inside the {} m band",
                    lod::band_m()[k]
                );
            }
            if level > lod::base_level() as u32 {
                assert!(
                    distance_m - slack <= lod::band_m()[k - 1],
                    "level {level} tile listed {distance_m:.0} m out, past its {} m band",
                    lod::band_m()[k - 1]
                );
            }
            per_level[k] += 1;
        }
        eprintln!("eye {eye}: listed per level L7..L11: {per_level:?}");
        if eye == 0 {
            assert!(
                per_level[4] > 100,
                "the finest band is empty: {per_level:?}"
            );
            assert_eq!(per_level[0], 0, "the base is below a 12 m eye's horizon");
        }
    }
    assert!(
        per_level.iter().all(|&n| n > 0),
        "a band is empty: {per_level:?}"
    );
}

/// A column with a chosen surface word and stable ID, so a clutter fixture can
/// say what the ground is made of. The surface word is `material | biome << 8`,
/// exactly as `planet_terrain::surface_code` packs it.
fn ground(position: Vec3, material: u32, id: u32) -> GpuCell {
    let mut cell = column(position, 6, 2., 0.);
    cell.metadata[1] = material;
    cell.metadata[3] = id;
    cell
}

/// `params` with the clutter rule turned on: a reach, and every chance forced
/// so that the MATERIAL gate is the only thing left deciding. A chance of one
/// means "whatever this ground can grow, it grows"; zero means nothing does.
fn clutter_params(count: usize, camera_height: f32, reach: f32, chance: f32) -> PlanetParams {
    let mut params = params(count, camera_height, 200.);
    params.clutter.x = reach;
    params.clutter_chance = Vec4::splat(chance);
    params.clutter_more.y = chance;
    params
}

#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib actual_gpu_clutter -- --ignored --nocapture"]
fn actual_gpu_clutter_lists_a_cell_by_its_ground_its_level_and_its_range() {
    let gpu = VisibilityGpu::new();
    // Under the camera, then 30 m out, then 60 m out. At an eye height of 10 m
    // those stand 10, 31.6 and 60.8 m away, so a reach can be put between them.
    let near = Vec3::new(0., 0., RADIUS);
    let mid = Vec3::new(30., 0., RADIUS);
    let far = Vec3::new(60., 0., RADIUS);
    // Pasture, jungle and swamp sod grow everything; beach sand and stone grow
    // a pebble; desert sand and snow also grow a dead shrub; the seabed grows
    // nothing at all, and that is the material gate's own clause.
    let cells = [
        ground(near, 2, 11),
        ground(mid, 3, 22),
        ground(far, 7, 33),
        ground(Vec3::new(-30., 0., RADIUS), 0, 44),
        ground(Vec3::new(-60., 0., RADIUS), 5, 55),
    ];
    let listed = |reach: f32, chance: f32| {
        gpu.run(&cells, clutter_params(cells.len(), 10., reach, chance))
            .clutter
    };

    // Every ground that can grow something, inside a reach that covers them
    // all. The seabed is the one that is left out.
    assert_eq!(listed(100., 1.), vec![0, 1, 2, 4], "the material decides");

    // The reach is a reach: the same cells, a shorter one.
    assert_eq!(
        listed(50., 1.),
        vec![0, 1],
        "beyond the reach grows nothing"
    );
    assert_eq!(listed(20., 1.), vec![0], "and nearer still, only the one");
    assert_eq!(listed(0., 1.), Vec::<u32>::new(), "a reach of zero is off");

    // The chances are the chances. Nothing rolls under zero, so nothing is
    // listed however good the ground is, which is what lets `scatter.ron` turn
    // a kind off rather than only make it rare.
    assert_eq!(listed(100., 0.), Vec::<u32>::new(), "no chance, no clutter");

    // Clutter is the finest tier's alone: a coarser cell is not listed even
    // standing on pasture under the camera, because its blades would have to
    // cover four or sixteen cells' worth of ground.
    let mut coarse = ground(near, 2, 11);
    coarse.metadata[0] = 6 | ((TEST_FINEST_LEVEL - 1) << 8);
    assert_eq!(
        gpu.run(&[coarse], clutter_params(1, 10., 100., 1.)).clutter,
        Vec::<u32>::new(),
        "only the finest tier grows clutter"
    );
}

/// The landing's cross-fade (`detail-fade`) on the real visibility pass: while
/// it runs, a cell only the new partition draws is listed as NEW, one only the
/// old partition draws as OLD, one both draw alike once and unmarked; and
/// with no fade running the old partition is not consulted at all.
#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib actual_gpu_cross_fade -- --ignored --nocapture"]
fn actual_gpu_cross_fade_lists_each_partition_it_draws() {
    let gpu = VisibilityGpu::new();
    let cells = [column(Vec3::new(0., 0., RADIUS), 6, 2., 0.)];
    // The fixture's tile is at the finest level: bands of -2 draw it, bands
    // of 2 (a band no dot product reaches) do not.
    let fading = |now: f32, before: f32, running: f32| {
        let mut p = params(1, 100., 10.);
        p.bands = Vec4::splat(now);
        p.bands_prev = Vec4::splat(before);
        p.fade = Vec4::new(0., 0.5, running, 0.);
        p
    };
    expect(&gpu, &cells, fading(-2., 2., 1.), &[PART_NEW], &[]);
    expect(&gpu, &cells, fading(2., -2., 1.), &[PART_OLD], &[]);
    expect(&gpu, &cells, fading(-2., -2., 1.), &[0], &[]);
    expect(&gpu, &cells, fading(-2., 2., 0.), &[0], &[]);
    expect(&gpu, &cells, fading(2., -2., 0.), &[], &[]);
}

/// The two halves of the fine regions (`two-set-dissolve`): the same fine
/// cell in the current set (slot 4, half 1) and in the set the landing
/// dissolves from (slot 0, half 0). Drawn alike by both partitions it is
/// listed once, from the current set, and its old twin stands aside; drawn
/// by one, it is listed from that one's set alone; drawn differently, once
/// from each, NEW and OLD. Outside a dissolve the old half is idle.
#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib actual_gpu_cross_fade -- --ignored --nocapture"]
fn actual_gpu_cross_fade_draws_each_partition_from_its_own_set() {
    let gpu = VisibilityGpu::new();
    let tile = column(Vec3::new(0., 0., RADIUS), 6, 2., 0.);
    let blank = GpuCell {
        direction_height: [0.; 4],
        corners: [[0.; 4]; 6],
        metadata: [0; 4],
        owner_a: [0.; 4],
        owner_b: [0.; 4],
        floors: [0.; 4],
        spare: [0; 4],
    };
    // No base, one record per region: slots 0..4 are half 0, 4..8 half 1.
    let mut cells = [blank; 8];
    cells[0] = tile;
    cells[4] = tile;
    let halves = |now: f32, before: f32, running: f32| {
        let mut p = params(8, 100., 10.);
        p.lod_offsets = UVec4::new(0, 1, 1, 0);
        p.lod_counts = UVec4::new(1, 0, 0, 0);
        p.lod_counts_prev = if running > 0.5 {
            UVec4::new(1, 0, 0, 0)
        } else {
            UVec4::ZERO
        };
        p.bands = Vec4::splat(now);
        p.bands_prev = Vec4::splat(before);
        p.fade = Vec4::new(0., 0.5, running, 0.);
        p
    };
    expect(&gpu, &cells, halves(-2., -2., 1.), &[4], &[]);
    expect(&gpu, &cells, halves(-2., 2., 1.), &[4 | PART_NEW], &[]);
    expect(&gpu, &cells, halves(2., -2., 1.), &[PART_OLD], &[]);
    // Both draw it, the old partition halfway through its band's ring (a
    // fade of a half at the tile) and the new one wholly: listed from each.
    let mut differ = halves(-2., -2., 1.);
    differ.bands_prev = Vec4::splat(0.9);
    differ.bands_prev_in = Vec4::splat(1.1);
    expect(&gpu, &cells, differ, &[4 | PART_NEW, PART_OLD], &[]);
    expect(&gpu, &cells, halves(-2., 2., 0.), &[4], &[]);
    expect(&gpu, &cells, halves(2., -2., 0.), &[], &[]);
}

/// Who a listed record is, across sets: a base record by its slot (the base is
/// one copy), a fine one by its level and its exact key, the same in every set
/// that lays it.
fn identity(records: &[GpuCell], base: usize, entry: u32) -> (u32, u32) {
    let slot = (entry & PART_MASK) as usize;
    let cell = &records[slot];
    if slot < base {
        (0, slot as u32)
    } else {
        (cell.metadata[0] >> 8, cell.key())
    }
}

/// `two-set-dissolve`: a landing's dissolve draws the whole of both
/// partitions, each from its own set's records. On real fine sets laid round
/// two anchors, the shipped visibility pass lists the old partition alone (the
/// frame before the landing), the new one alone (the frame after it), and the
/// dissolve between them, with the old set in one half of the fine regions and
/// the new set in the other. The dissolve's old half (OLD and BOTH entries) is
/// exactly the old partition's list, cell for cell, and its new half (NEW and
/// BOTH) exactly the new one's: no ring of either is missing, which is the ring
/// that used to switch at once (`LOD_FADE partial`), and nothing is listed
/// twice. Ground and trees both. The cases are the landings that measured
/// short: a step on foot, a fast descent past the cover's margin, the climb
/// that drops level 11, the descent that brings it back, and the climb that
/// empties the fine levels and the descent that refills them.
#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib dissolve_draws -- --ignored --nocapture"]
fn a_dissolve_draws_both_partitions_whole_on_real_fine_sets() {
    let gpu = VisibilityGpu::new();
    let width = 0.3;
    let a = Vec3::new(0.8776, 0.4794, 0.0).normalize();
    let tangent = Vec3::Y.cross(a).normalize();
    let axis = a.cross(tangent).normalize();
    let columns = crate::config::ColumnSettings::default();
    let edits = pbd_core::edits::Edits::new();
    let base = lod::base_records(&topology::dual_sphere(lod::base_level() as u32));
    let blank = GpuCell {
        direction_height: [0.; 4],
        corners: [[0.; 4]; 6],
        metadata: [0; 4],
        owner_a: [0.; 4],
        owner_b: [0.; 4],
        floors: [0.; 4],
        spare: [0; 4],
    };
    // (height the old set was laid from, height the new one was, metres moved)
    let cases: [(&str, f32, f32, f32); 6] = [
        ("a step on foot", 2.0, 2.0, 41.0),
        ("a fast descent past the margin", 90.0, 45.0, 220.0),
        ("the climb that drops level 11", 250.0, 340.0, 150.0),
        ("the descent that brings it back", 340.0, 250.0, 150.0),
        (
            "the climb that empties the fine levels",
            2300.0,
            2600.0,
            300.0,
        ),
        ("the descent that refills them", 2600.0, 2300.0, 300.0),
    ];
    let mut short_before = 0;
    for (name, h_old, h_new, d) in cases {
        let b = Quat::from_axis_angle(axis, d / planet_radius()) * a;
        let lay = |anchor: Vec3, h: f32, replacing| {
            lod::generate_fine_live(
                anchor,
                lod::live_bands_m(planet_radius() + h, planet_radius()),
                lod::regen_m(h),
                &columns,
                &edits,
                4,
                replacing,
                width,
            )
        };
        let old = lay(a, h_old, None);
        let new = lay(b, h_new, Some(old.replaced()));
        let (old_lod, new_lod) = (lod::LodParams::of(&old), lod::LodParams::of(&new));
        // What the shader used to need of the new records, for the record:
        // the cases include landings that switched a ring at once before.
        let covered = lod::fade_covered(&old_lod, &new);
        short_before += usize::from(covered.is_err());
        // The fade centres as the game has them at a landing: the old one
        // trailing toward the camera as far as its fit lets it, the new one
        // that, held inside the new set's fit.
        let old_centre = toward(a, b, old.fit_m() / planet_radius());
        let new_centre = toward(b, old_centre, new.fit_m() / planet_radius());
        // Base, then half 0 (the old set) and half 1 (the new one).
        let capacity = old
            .levels
            .iter()
            .chain(&new.levels)
            .map(|l| l.len())
            .max()
            .unwrap()
            .max(1);
        let mut records = base.clone();
        for set in [&old, &new] {
            for level in &set.levels {
                records.extend_from_slice(level);
                records.extend(std::iter::repeat_n(blank, capacity - level.len()));
            }
        }
        let slots = records.len();
        let counts =
            |set: &lod::FineSet| UVec4::from_array(set.levels.each_ref().map(|l| l.len() as u32));
        // Far enough up, looking down, that the horizon and the frustum keep
        // every fine cell of both sets, and a foliage range past all of them.
        let mid = (a + b).normalize();
        let camera = mid * (planet_radius() + 20_000.);
        let up = mid.cross(axis).normalize();
        let mut params = params(slots, 0., 0.);
        params.camera = camera.extend(1.);
        params.clip_from_body =
            Mat4::perspective_infinite_reverse_rh(std::f32::consts::FRAC_PI_2, 1.0, 1.0)
                * Mat4::look_at_rh(camera, Vec3::ZERO, up);
        params.settings = Vec4::new(planet_radius(), slots as f32, 0., 1.0e6);
        params.water_absorption.w = planet_radius() - 0.5;
        params.lod_offsets = UVec4::new(base.len() as u32, capacity as u32, 0, 0);
        let alone = |half: u32, set: &lod::FineSet, centre: Vec3, part: &lod::LodParams| {
            let mut p = params.clone();
            p.lod_offsets.z = half;
            p.lod_counts = counts(set);
            p.lod = centre.extend(lod::base_level() as f32);
            p.bands = part.bands;
            p.bands_in = part.bands_in;
            p.anchor = set.anchor.extend(0.);
            gpu.run_with_capacities(&records, p, [2 * slots; 2])
        };
        let before = alone(0, &old, old_centre, &old_lod);
        let after = alone(1, &new, new_centre, &new_lod);
        let mut p = params.clone();
        p.lod_offsets.z = 1;
        p.lod_counts = counts(&new);
        p.lod_counts_prev = counts(&old);
        p.lod = new_centre.extend(lod::base_level() as f32);
        p.bands = new_lod.bands;
        p.bands_in = new_lod.bands_in;
        p.anchor = new.anchor.extend(0.);
        p.lod_prev = old_centre.extend(0.);
        p.bands_prev = old_lod.bands;
        p.bands_prev_in = old_lod.bands_in;
        p.fade = Vec4::new(0., 0.5, 1., 0.);
        let dissolve = gpu.run_with_capacities(&records, p, [2 * slots; 2]);
        let half_of = |list: &[u32], mark: u32| {
            let mut ids: Vec<(u32, u32)> = list
                .iter()
                .filter(|&&e| e >> 30 == 0 || e >> 30 == mark >> 30)
                .map(|&e| identity(&records, base.len(), e))
                .collect();
            ids.sort_unstable();
            ids
        };
        let all = |list: &[u32]| {
            let mut ids: Vec<(u32, u32)> = list
                .iter()
                .map(|&e| identity(&records, base.len(), e))
                .collect();
            ids.sort_unstable();
            ids
        };
        for (what, drawn_old, drawn_new, listed) in [
            ("ground", &before.terrain, &after.terrain, &dissolve.terrain),
            ("trees", &before.foliage, &after.foliage, &dissolve.foliage),
        ] {
            let old_half = half_of(listed, PART_OLD);
            let new_half = half_of(listed, PART_NEW);
            assert!(
                old_half.windows(2).all(|w| w[0] != w[1]),
                "{name}: a {what} cell listed twice in the old half"
            );
            assert!(
                new_half.windows(2).all(|w| w[0] != w[1]),
                "{name}: a {what} cell listed twice in the new half"
            );
            // What one list has and the other lacks, by level, with the
            // first few of each.
            let differ = |half: &[(u32, u32)], alone: &[(u32, u32)]| {
                let half: std::collections::BTreeSet<_> = half.iter().copied().collect();
                let alone: std::collections::BTreeSet<_> = alone.iter().copied().collect();
                let missing: Vec<_> = alone.difference(&half).copied().collect();
                let extra: Vec<_> = half.difference(&alone).copied().collect();
                (missing, extra)
            };
            // A cell the column tier holds in one set and not the other has
            // its record's surface rewritten from its column
            // (`reconcile_surface`: height and top material), and that can
            // grow or remove its tree. That is the tier switching at a
            // landing (`two-set-dissolve` section 6, left open), not the
            // partition: such a tree is set aside, and counted.
            let finest = |set: &lod::FineSet| -> std::collections::HashMap<u32, GpuCell> {
                set.levels[3].iter().map(|c| (c.key(), *c)).collect()
            };
            let (old_finest, new_finest) = (finest(&old), finest(&new));
            let rewritten = |id: &(u32, u32)| {
                id.0 == lod::finest_level() as u32
                    && match (old_finest.get(&id.1), new_finest.get(&id.1)) {
                        (Some(a), Some(b)) => {
                            a.metadata[1] != b.metadata[1]
                                || a.direction_height[3].to_bits()
                                    != b.direction_height[3].to_bits()
                        }
                        _ => false,
                    }
            };
            for (which, half, alone) in [
                ("old", &old_half, all(drawn_old)),
                ("new", &new_half, all(drawn_new)),
            ] {
                let (mut missing, mut extra) = differ(half, &alone);
                if what == "trees" {
                    let before = missing.len() + extra.len();
                    missing.retain(|id| !rewritten(id));
                    extra.retain(|id| !rewritten(id));
                    let set_aside = before - missing.len() - extra.len();
                    if set_aside > 0 {
                        eprintln!(
                            "{name}: {set_aside} tree(s) of the {which} half on cells the column tier rewrote"
                        );
                    }
                }
                assert!(
                    missing.is_empty() && extra.is_empty(),
                    "{name}: the dissolve's {which} half is not the {which} partition's {what}: \
                     {} missing (first {:?}), {} extra (first {:?})",
                    missing.len(),
                    &missing[..missing.len().min(6)],
                    extra.len(),
                    &extra[..extra.len().min(6)],
                );
            }
            // An OLD entry is a record of the old set or the base, never of
            // the current set; a NEW or BOTH one never of the old set.
            let old_set = base.len()..base.len() + 4 * capacity;
            for &e in listed.iter() {
                let slot = (e & PART_MASK) as usize;
                if e >> 30 == PART_OLD >> 30 {
                    assert!(slot < base.len() || old_set.contains(&slot));
                } else {
                    assert!(
                        !old_set.contains(&slot),
                        "{name}: the old set drawn for the new partition"
                    );
                }
            }
            let marks = |m: u32| listed.iter().filter(|&&e| e >> 30 == m).count();
            eprintln!(
                "{name}: {what} old {} new {} | dissolve: both {} new {} old {} | cover {}",
                drawn_old.len(),
                drawn_new.len(),
                marks(0),
                marks(1),
                marks(2),
                covered
                    .as_ref()
                    .map_or_else(|why| why.clone(), |()| "held".into())
            );
        }
    }
    assert!(
        short_before >= 3,
        "the cases should include landings whose records stop short of the old partition"
    );
}

/// `river-cache` design 7: a far river's water sheet is listed where it is
/// drawn, at its own surface, not on the sea's sphere. The owner's river
/// stands 90 m over the sea; a cell of it 100 m ahead of an eye on its bank
/// looking level put the tested point 92 m under the eye, out of the view,
/// and the channel read dry from the tier's edge outward.
#[test]
#[ignore = "requires a GPU; run cargo test -p pbd-app --lib far_river -- --ignored --nocapture"]
fn actual_gpu_lists_a_far_river_s_sheet_at_its_own_surface() {
    let gpu = VisibilityGpu::new();
    let surface_m = 90.0f32;
    // A river cell `ahead` metres along +X from the point under the eye, its
    // ground two metres under its water, the river's surface in `spare.w`.
    let river = |ahead: f32| {
        let mut cell = column(Vec3::new(ahead, 0., RADIUS + surface_m - 2.), 6, 1.4, 0.);
        cell.spare[3] = surface_m.to_bits();
        cell
    };
    let cells = [river(100.), river(-100.), river(300.)];
    let mut eye = params(cells.len(), surface_m + 1.6, 10.);
    let camera = eye.camera.truncate();
    // The desktop camera: reverse-Z perspective, 60 degrees high, looking
    // level along the ground toward +X.
    eye.clip_from_body = Mat4::perspective_infinite_reverse_rh(60f32.to_radians(), 16. / 9., 0.1)
        * Mat4::look_at_rh(camera, camera + Vec3::X, Vec3::Z);
    let seen = gpu.run(&cells, eye.clone());
    // The two ahead are listed, the one behind is not.
    assert_eq!(seen.water, 2, "{seen:?}");

    // The sea's sheet is still tested on the sea's sphere: the same cells
    // without a river, under the sea, are listed as before (none here: the
    // sea under an eye 92 m up is out of a level view this close).
    let dry: Vec<GpuCell> = cells
        .iter()
        .map(|c| {
            let mut c = *c;
            c.spare[3] = 0;
            c
        })
        .collect();
    assert_eq!(gpu.run(&dry, eye).water, 0);
}

/// `intro-cutscene` design 58: crossing the trees' cutoff, their reach comes
/// on (and goes off) over the fade time, never in one frame.
#[test]
fn the_trees_reach_dissolves_by_time() {
    let mut r = TreeReach::new(false);
    assert_eq!(r.on, 0.0);
    r.step(true, 10.0, 0.5);
    assert_eq!(r.on, 0.0, "the first frame only starts the clock");
    let mut seen = Vec::new();
    for i in 1..=12 {
        r.step(true, 10.0 + i as f32 / 60.0, 0.5);
        seen.push(r.on);
    }
    assert!(seen.windows(2).all(|w| w[1] >= w[0]));
    assert!(seen[0] > 0.0 && seen[0] < 0.1, "{seen:?}");
    assert!(seen[11] < 1.0, "half a second has not passed: {seen:?}");
    for i in 13..=40 {
        r.step(true, 10.0 + i as f32 / 60.0, 0.5);
    }
    assert_eq!(r.on, 1.0);
    assert!(r.coming);
    r.step(false, 10.0 + 41.0 / 60.0, 0.5);
    assert!(r.on < 1.0 && r.on > 0.9 && !r.coming);
}

/// The shader gates every tree representation by the reach, and the far
/// canopy reads the same gate, so what the trees leave the canopy covers.
#[test]
fn the_canopy_and_the_trees_read_one_gate() {
    let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
    for line in [
        "fn tree_show(base: vec3<f32>, r: u32) -> f32 { return reach_gate(tree_show_at(base, r)); }",
        "fn ring_show(base: vec3<f32>) -> f32 { return reach_gate(ring_show_at(base)); }",
        "fn far_show(base: vec3<f32>) -> f32 { return reach_gate(far_show_at(base)); }",
        "present = show_amount(far_show(input.position));",
        "let k = cover*(1.0 - present);",
    ] {
        assert!(src.contains(line), "{line}");
    }
}
