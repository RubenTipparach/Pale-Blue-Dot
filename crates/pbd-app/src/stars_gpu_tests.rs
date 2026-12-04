//! The star field's placement, run (`intro-cutscene` design 53):
//! `stars.wgsl`'s own `star_clip`, sliced from the file, on a GPU adapter.
//! The owner: "background stars should render as a projection behind every
//! other render objects". A star is a direction at infinity: for one view
//! rotation its place on screen is the same from any eye, however far the
//! eye is from the render origin or which world's frame it stands in, and it
//! lies on the far plane. Skipped, loudly, where there is no adapter at all.

use bevy::math::{Mat3, Mat4, Quat, Vec2, Vec3};
use wgpu::util::DeviceExt;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN | wgpu::Backends::METAL,
        ..Default::default()
    });
    let adapter = bevy::tasks::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .ok()?;
    bevy::tasks::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

/// `stars.wgsl` between its `star_clip` markers.
fn star_clip_source() -> String {
    let stars = include_str!("../../../assets/shaders/stars.wgsl").replace("\r\n", "\n");
    let start = stars
        .find("// ---- star_clip")
        .expect("stars.wgsl's star_clip moved; update the slice");
    let end = stars
        .find("// ---- end star_clip")
        .expect("stars.wgsl's star_clip end moved; update the slice");
    stars[start..end].to_string()
}

/// The viewport the stars are placed on, pixels.
const VIEWPORT: Vec2 = Vec2::new(1920.0, 1080.0);

/// Every star's NDC (x, y, z) for one camera and one field turn.
fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    clip_from_world: Mat4,
    field: Mat3,
    stars: &[(Vec3, Vec2)],
) -> Vec<Vec3> {
    let source = format!(
        "{}\n{}",
        star_clip_source(),
        r#"
struct Probe { clip_from_world: mat4x4<f32>, field: mat4x4<f32>, viewport: vec4<f32> }
struct Star { local: vec4<f32>, corner: vec4<f32> }
@group(0) @binding(0) var<uniform> probe: Probe;
@group(0) @binding(1) var<storage, read> stars: array<Star>;
@group(0) @binding(2) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&stars)) { return; }
    let f = mat3x3<f32>(probe.field[0].xyz, probe.field[1].xyz, probe.field[2].xyz);
    let s = stars[id.x];
    out[id.x] = star_clip(probe.clip_from_world, f, s.local.xyz, s.corner.xy, probe.viewport.xy);
}
"#
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("stars"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let mut uniform: Vec<f32> = clip_from_world.to_cols_array().to_vec();
    uniform.extend(Mat4::from_mat3(field).to_cols_array());
    uniform.extend([VIEWPORT.x, VIEWPORT.y, 0.0, 0.0]);
    let bytes: Vec<u8> = uniform.iter().flat_map(|f| f.to_le_bytes()).collect();
    let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let star_bytes: Vec<u8> = stars
        .iter()
        .flat_map(|(p, c)| [p.x, p.y, p.z, 0.0, c.x, c.y, 0.0, 0.0])
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let star_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &star_bytes,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (stars.len() * 16) as u64;
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: star_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups((stars.len() as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &read, 0, size);
    queue.submit([encoder.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let data = slice.get_mapped_range();
    let floats: Vec<f32> = data
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().expect("four bytes")))
        .collect();
    floats
        .chunks_exact(4)
        .map(|c| Vec3::new(c[0] / c[3], c[1] / c[3], c[2] / c[3]))
        .collect()
}

/// Bevy's camera: an infinite reverse-z perspective times the view from
/// the world of a camera at `eye` turned by `rot`.
fn camera(eye: Vec3, rot: Quat) -> Mat4 {
    let projection =
        Mat4::perspective_infinite_reverse_rh(60f32.to_radians(), VIEWPORT.x / VIEWPORT.y, 0.1);
    projection * Mat4::from_rotation_translation(rot, eye).inverse()
}

/// One view rotation, the field in one turn, and the eye at the render
/// origin, 20,000 km off it (the parked voyage's distances) and inside a
/// visited world's frame a few thousand km away along another axis: every
/// star in front of the camera lands on the same pixel from each, and on the
/// far plane. The old placement (a 180 km shell held 8 km from the eye
/// toward the planet) moved them by degrees.
#[test]
fn a_star_stands_at_infinity_behind_everything() {
    let Some((device, queue)) = device() else {
        eprintln!("SKIPPED: no Vulkan or Metal adapter, the star field was not run");
        return;
    };
    let turn = Quat::from_euler(bevy::math::EulerRot::YXZ, 2.1, 0.9, -0.6);
    let rot = Quat::from_euler(bevy::math::EulerRot::YXZ, -0.7, 0.25, 0.05);
    let field = Mat3::from_quat(turn);
    // Stars laid as `scene::setup` lays them, 180 km out, with corners.
    let stars: Vec<(Vec3, Vec2)> = (0..400)
        .map(|i| {
            let a = i as f32 * 2.399_963;
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 400.0;
            let r = (1.0 - y * y).sqrt();
            let corner = Vec2::new([-1.0, 1.0][i % 2], [-1.0, 1.0][(i / 2) % 2]) * 2.5;
            (Vec3::new(r * a.cos(), y, r * a.sin()) * 180_000.0, corner)
        })
        .collect();
    let eyes = [
        Vec3::ZERO,
        Vec3::new(2.0e7, -3.0e6, 1.1e7),
        Vec3::new(-4.2e6, 7.9e6, 120.0),
    ];
    let seen: Vec<Vec<Vec3>> = eyes
        .iter()
        .map(|&eye| run(&device, &queue, camera(eye, rot), field, &stars))
        .collect();
    let mut in_view = 0;
    for (i, star) in seen[0].iter().enumerate() {
        // behind the camera, w is negative and the star is clipped
        let toward = rot.inverse() * (turn * stars[i].0.normalize());
        if toward.z >= -0.05 {
            continue;
        }
        if star.x.abs() > 1.0 || star.y.abs() > 1.0 {
            continue;
        }
        in_view += 1;
        for (k, other) in seen.iter().enumerate().skip(1) {
            let px =
                (Vec2::new(other[i].x, other[i].y) - Vec2::new(star.x, star.y)) * VIEWPORT / 2.0;
            assert!(
                px.length() < 0.01,
                "star {i} moves {:.3} px between the eye at {:?} and at {:?}",
                px.length(),
                eyes[0],
                eyes[k]
            );
        }
        for other in &seen {
            assert_eq!(other[i].z, 0.0, "star {i} is not on the far plane");
        }
    }
    assert!(
        in_view > 40,
        "only {in_view} stars in view; the test sees nothing"
    );
}
