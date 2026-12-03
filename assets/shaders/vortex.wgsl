// The vortex's tunnel (`intro-cutscene` design 33): light, not a surface.
// Drawn additive and unlit on the baked tube (`vortex.glb`, 6 m round, y
// from -50 to 50, turned so its y runs down the tunnel), seen from inside.
// Three copies of the tube at different radii are its layers: each draws
// its own streaks, so the near and the far slide past at different rates
// (parallax). Nothing is rebuilt a frame: one uniform carries the shot's
// clock, how far it has fallen and the era's colours.
//
// - The streaks: the tube is cut round into lanes, each lane a run of
//   dashes rushing toward the eye. A dash is bright at its head and fades
//   and narrows to its tail, with a soft glow across it; its length, width,
//   speed and colour come from a hash of its lane and its place in it.
// - The colour runs from the edge's deep blue and violet near the eye to
//   the core's gold and white down the tunnel.
// - The tunnel twists as it pulls in: the angle turns with depth and time.
// - The core at the far end (a disc across it, layer 3) glows and pulses; faint wisps and sparks drift
//   between the streaks (the outer layer only, so they are drawn once).

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip

struct Vortex {
    // rgb the colour near the eye (deep blue, violet), w the brightness
    edge: vec4<f32>,
    // rgb the colour midway, w the twist (radians a metre of depth)
    mid: vec4<f32>,
    // rgb the core's colour (gold, white), w its pulse (1 at rest)
    core: vec4<f32>,
    // x the shot's clock, s; y how far it has fallen, m; z the layer (0
    // near, 2 far); w the eye's place down the tube, local y
    look: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> vortex: Vortex;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec3<f32>,
};

@vertex
fn vertex(v: Vertex) -> Out {
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    var out: Out;
    out.clip = position_world_to_clip(world.xyz);
    out.local = v.position;
    return out;
}

const TAU: f32 = 6.2831853;

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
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

// The depth's colour: the edge's near the eye, the mid's, the core's far down.
fn depth_colour(d: f32) -> vec3<f32> {
    let a = mix(vortex.edge.rgb, vortex.mid.rgb, smoothstep(4.0, 28.0, d));
    return mix(a, vortex.core.rgb, smoothstep(26.0, 56.0, d));
}

// One layer of streaks at angle `a` (radians) and depth `d` (m from the eye).
fn streaks(a: f32, d: f32, layer: f32, fall: f32) -> vec3<f32> {
    // lanes round the tube: fewer near (the inner layer), more far
    let lanes = mix(26.0, 54.0, layer * 0.5);
    let x = a / TAU * lanes;
    var light = vec3<f32>(0.0);
    // two staggered rows of lanes, so streaks overlap and vary
    for (var row = 0; row < 2; row = row + 1) {
        let shift = f32(row) * 0.5;
        let lane = floor(x + shift);
        let across = fract(x + shift) - 0.5;
        let k = vec2<f32>(lane, layer * 7.0 + f32(row) * 3.0);
        let present = hash2(k + 1.7);
        if present < 0.25 {
            continue;
        }
        let speed = 0.75 + 0.55 * hash2(k + 4.1);
        let period = 18.0 + 22.0 * hash2(k + 8.3);
        let len = 3.0 + 11.0 * hash2(k + 2.9) * (0.6 + 0.4 * layer * 0.5);
        let phase = hash2(k + 6.6) * period;
        // q: how far behind the dash's head this point is; the head leads, nearest the eye
        let s = d + fall * speed + phase;
        let n = floor(s / period);
        let q = s - n * period;
        if q > len {
            continue;
        }
        let u = q / len;
        // each dash in a lane its own: brightness and hue from its number
        let own = hash2(vec2<f32>(lane + n * 17.0, layer + f32(row)));
        let width = (0.035 + 0.06 * hash2(k + 3.3)) * (1.0 - 0.8 * u);
        let line = exp(-(across * across) / (width * width));
        let glow = exp(-(across * across) / (width * width * 9.0)) * 0.22;
        // a soft head, then a long fade to the tail
        let head = smoothstep(0.0, 0.06, u) * pow(1.0 - u, 1.8) * (0.55 + 0.9 * own);
        let hue = mix(depth_colour(d), mix(vortex.mid.rgb, vortex.core.rgb, own), 0.35);
        light = light + hue * (line + glow) * head;
    }
    return light;
}

// The core: the disc across the tunnel's far end (layer 3), a bright eye
// that pulses, with a slow swirl in it.
fn core_disc(p: vec2<f32>, t: f32) -> vec3<f32> {
    let r = length(p) / 6.0;
    let a = atan2(p.y, p.x);
    let pulse = vortex.core.w;
    let swirl = 0.5 + 0.5 * sin(a * 5.0 + r * 14.0 - t * 3.0);
    let hot = exp(-r * r * 9.0) * 3.2 * pulse;
    let body = exp(-r * r * 1.0) * (0.75 + 0.35 * swirl);
    let white = vec3<f32>(1.0, 0.97, 0.92);
    return mix(vortex.core.rgb, white, exp(-r * r * 14.0)) * (hot + body)
        + vortex.mid.rgb * smoothstep(1.0, 0.4, r) * 0.25;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let layer = vortex.look.z;
    let t = vortex.look.x;
    let fall = vortex.look.y;
    if layer > 2.5 {
        return vec4<f32>(core_disc(in.local.xy, t) * vortex.edge.w, 0.0);
    }
    // depth from the eye down the tunnel, m
    let d = vortex.look.w - in.local.y;
    // the twist as it pulls in: the angle turned by depth and by time
    let twist = vortex.mid.w;
    let a = atan2(in.local.z, in.local.x) + d * twist + t * (0.35 + 0.08 * layer);
    let wrapped = a - floor(a / TAU) * TAU;
    var light = streaks(wrapped, d, layer, fall * (1.0 + 0.12 * (2.0 - layer)));
    // the far end is the core: a glow that pulses
    let pulse = vortex.core.w;
    if layer > 1.5 {
        let core = exp(-max(56.0 - d, 0.0) / 7.0) * 1.6 * pulse;
        light = light + vortex.core.rgb * core;
        // the tube itself faintly lit, darker near the eye
        light = light + depth_colour(d) * 0.05 * smoothstep(0.0, 30.0, d);
        // wisps: slow noise, violet and teal
        let p = vec3<f32>(cos(wrapped) * 2.2, sin(wrapped) * 2.2, (d + fall * 0.35) * 0.06);
        let wisp = smoothstep(0.52, 0.92, noise3(p + vec3<f32>(0.0, 0.0, t * 0.05)));
        light = light + mix(vortex.edge.rgb, vortex.mid.rgb, noise3(p * 1.7 + 3.0)) * wisp * 0.22;
        // sparks: rare bright points rushing past
        let cell = vec2<f32>(floor(wrapped / TAU * 180.0), floor((d + fall * 1.3) / 1.2));
        let spark = hash2(cell + 11.0);
        if spark > 0.986 {
            let fx = fract(wrapped / TAU * 180.0) - 0.5;
            let fy = fract((d + fall * 1.3) / 1.2) - 0.5;
            light = light + vortex.core.rgb * exp(-(fx * fx + fy * fy) * 30.0) * 1.4;
        }
    }
    // nothing at the eye's own plane, so the tube's mouth never shows as an edge
    let near = smoothstep(-2.0, 6.0, d);
    return vec4<f32>(light * vortex.edge.w * near, 0.0);
}
