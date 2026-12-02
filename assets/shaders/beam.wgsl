// The saucer's beam (`intro-cutscene` design 23v): light in the air, not a
// surface. Drawn additive, one face a pixel (the near faces from outside,
// the far ones from inside), so a covered pixel takes one sample whether the
// eye is outside the cone or standing in it, and the light between the eye
// and a figure standing in it is drawn over the figure, clipped where the
// ray meets it (`occ_a`, `occ_b`). The well's end is its source, brightest.
//
// The cone's mesh is Bevy's conical frustum, y from -0.5 (the ground, its
// wide end) to 0.5 (the well), scaled by its transform to the beam's length.
// Each pixel's ray is measured against the beam's axis: its nearest distance
// to the axis over the cone's radius there is how much light it crosses,
// full on the axis and nothing at the silhouette.
//
// A pool (`look.y` one) is a disc on the ground: a soft round glow.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::{view, globals}

struct Beam {
    // rgb the light at the well, w the cone's radius there (local)
    top: vec4<f32>,
    // rgb the light at the ground, w the cone's radius there (local)
    foot: vec4<f32>,
    // x brightness, y one for the ground's pool, z how soft the edge is (an
    // exponent on the depth of light), w how much dust drifts in it
    look: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> beam: Beam;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // the axis's two ends, render space
    @location(1) top: vec3<f32>,
    @location(2) bottom: vec3<f32>,
    // the cone's width scale (local x to render space)
    @location(3) width: f32,
    @location(4) uv: vec2<f32>,
};

@vertex
fn vertex(v: Vertex) -> Out {
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    var out: Out;
    out.clip = position_world_to_clip(world.xyz);
    out.world = world.xyz;
    out.top = (m * vec4<f32>(0.0, 0.5, 0.0, 1.0)).xyz;
    out.bottom = (m * vec4<f32>(0.0, -0.5, 0.0, 1.0)).xyz;
    out.width = length(m[0].xyz);
    out.uv = v.uv;
    return out;
}

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Value noise, 0..1.
fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(
        mix(hash3(i), hash3(i + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash3(i + vec3(0.0, 1.0, 0.0)), hash3(i + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let b = mix(
        mix(hash3(i + vec3(0.0, 0.0, 1.0)), hash3(i + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash3(i + vec3(0.0, 1.0, 1.0)), hash3(i + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(a, b, u.z);
}

@fragment
fn fragment(in: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // the pool on the ground: a round glow, brightest at its middle
    if beam.look.y > 0.5 {
        let d = length(in.uv - vec2<f32>(0.5)) * 2.0;
        let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.2);
        return vec4<f32>(beam.foot.rgb * a * beam.look.x, 0.0);
    }
    let eye = view.world_position;
    let ray = normalize(in.world - eye);
    let span = in.top - in.bottom;
    let length_m = max(length(span), 1e-3);
    // down the beam, from the well
    let axis = -span / length_m;
    // One sample a pixel: from outside the cone its near faces, which stand
    // in front of whatever is in the light, so the light between the eye and
    // it is drawn over it; from inside, its far faces.
    let eye_s = dot(eye - in.top, axis) / length_m;
    let eye_off = length((eye - in.top) - axis * eye_s * length_m);
    let eye_r = mix(beam.top.w, beam.foot.w, clamp(eye_s, 0.0, 1.0)) * in.width;
    let inside = eye_s > 0.0 && eye_s < 1.0 && eye_off < eye_r;
    if front == inside {
        return vec4<f32>(0.0);
    }
    // the point on the ray nearest the axis, and how far it is from it
    let w0 = eye - in.top;
    let b = dot(ray, axis);
    let d_ = dot(ray, w0);
    let e = dot(axis, w0);
    let denom = max(1.0 - b * b, 1e-4);
    let tc = max((b * e - d_) / denom, 0.0);
    let near_ray = eye + ray * tc;
    let along = clamp(dot(near_ray - in.top, axis) / length_m, 0.0, 1.0);
    let on_axis = in.top + axis * along * length_m;
    let off = length(near_ray - on_axis);
    // the cone's radius there, render space
    let radius = mix(beam.top.w, beam.foot.w, along) * in.width;
    let r = clamp(off / max(radius, 1e-3), 0.0, 1.0);
    // the depth of light the ray crosses: full on the axis, nothing at the edge
    let depth = pow(sqrt(max(1.0 - r * r, 0.0)), beam.look.z);
    // a ray along the beam crosses more of it (looking up it), capped
    let slant = clamp(1.0 / max(sqrt(denom), 0.5), 1.0, 1.8);
    // a soft brighter core on the axis
    let core = exp(-(r * r) / 0.06);
    // dust drifting up the light, slow
    let t = globals.time;
    let drift = near_ray - axis * t * 0.35;
    let haze = mix(1.0, 0.75 + 0.5 * noise3(drift * 0.6), beam.look.w);
    let motes = pow(noise3(near_ray * 5.0 - axis * t * 0.7), 16.0) * 3.0 * beam.look.w;
    // teal-white at the well, warming to pale yellow at the ground
    let colour = mix(beam.top.rgb, beam.foot.rgb, smoothstep(0.05, 0.95, along));
    // its source: the well, bright, the light pouring out of the opening
    let source = exp(-along * length_m / 1.4) * 3.0 * beam.look.w;
    let light = (depth * slant * haze + core * 0.5) * (1.0 + source) + motes * depth;
    return vec4<f32>(colour * light * beam.look.x, 0.0);
}
