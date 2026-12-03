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
    // exponent on the depth of light), w how much dust drifts in it (the
    // motes' density, and the well's glow)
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

// Four hashes of one cell, 0..1 each.
fn hash34(p: vec3<f32>) -> vec4<f32> {
    var q = fract(vec4<f32>(p.xyzx) * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    q = q + dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx);
}

// The dust motes (design 37): a grid of DUST_CELL m cells in the beam's own
// frame, scrolled up its axis, at most one mote a cell. The pixel's ray walks
// the cells it crosses inside the cone; each mote is projected to the screen
// and drawn as a square of whole pixels, 1 to 3 across, hard-edged.
const DUST_CELL: f32 = 0.3;
// how fast the grid rises, m/s
const DUST_RISE: f32 = 0.35;
// the most cells one ray walks
const DUST_STEPS: i32 = 128;
// a mote stays this share of a cell inside its walls, so the ray through the
// cell is the only ray that can see it
const DUST_MARGIN: f32 = 0.18;
// the chance of a mote in a cell on the axis, at the cone's edge, and over
// the ground (the dust kicked up from the sand), in its last DUST_KICK_M
const DUST_CORE: f32 = 0.30;
const DUST_EDGE: f32 = 0.05;
const DUST_GROUND: f32 = 0.45;
const DUST_KICK_M: f32 = 1.4;
// a mote's brightness against the beam's (its light times this)
const DUST_GAIN: f32 = 7.0;

// The pixel a world point lands on, framebuffer coordinates.
fn to_pixel(p: vec3<f32>) -> vec3<f32> {
    let c = position_world_to_clip(p);
    let ndc = c.xy / c.w;
    let px = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * view.viewport.zw + view.viewport.xy;
    return vec3<f32>(px, c.w);
}

// The motes this pixel sees, as light (rgb): the ray from `eye` along `ray`,
// the beam's axis from `top` along `axis`, `length_m` long, its radii
// scaled by `width`.
fn dust(
    frag: vec2<f32>,
    eye: vec3<f32>,
    ray: vec3<f32>,
    top: vec3<f32>,
    axis: vec3<f32>,
    length_m: f32,
    width: f32,
) -> vec3<f32> {
    // the beam's frame: u, v across it, z down it from the well
    var helper = vec3<f32>(1.0, 0.0, 0.0);
    if abs(axis.x) > 0.9 {
        helper = vec3<f32>(0.0, 0.0, 1.0);
    }
    let u = normalize(cross(axis, helper));
    let v = cross(axis, u);
    let rel = eye - top;
    let o = vec3<f32>(dot(rel, u), dot(rel, v), dot(rel, axis));
    let d = vec3<f32>(dot(ray, u), dot(ray, v), dot(ray, axis));
    // the stretch of ray inside the cone's bounding cylinder and its ends
    let r_max = max(beam.top.w, beam.foot.w) * width;
    let qa = d.x * d.x + d.y * d.y;
    let qb = o.x * d.x + o.y * d.y;
    let qc = o.x * o.x + o.y * o.y - r_max * r_max;
    let disc = qb * qb - qa * qc;
    if disc <= 0.0 || qa < 1e-6 {
        return vec3<f32>(0.0);
    }
    let sq = sqrt(disc);
    var t0 = (-qb - sq) / qa;
    var t1 = (-qb + sq) / qa;
    if abs(d.z) > 1e-5 {
        let za = (0.0 - o.z) / d.z;
        let zb = (length_m - o.z) / d.z;
        t0 = max(t0, min(za, zb));
        t1 = min(t1, max(za, zb));
    } else if o.z < 0.0 || o.z > length_m {
        return vec3<f32>(0.0);
    }
    t0 = max(t0, 0.3);
    if t1 <= t0 {
        return vec3<f32>(0.0);
    }
    let time = globals.time;
    // the grid rises: a cell's z is its index's less the scroll
    let scroll = time * DUST_RISE;
    let start = (o + d * t0 + vec3<f32>(0.0, 0.0, scroll)) / DUST_CELL;
    var cell = floor(start);
    let step_dir = sign(d);
    let inv = 1.0 / max(abs(d), vec3<f32>(1e-6));
    // ray metres to the next wall on each axis, and between walls
    var t_next = (select(start - cell, cell + 1.0 - start, step_dir > vec3<f32>(0.0))) * DUST_CELL * inv + t0;
    let t_delta = DUST_CELL * inv;
    // one pixel's width in m at one m from the eye
    let pix_at_1m = 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    let pixel = floor(frag);
    var light = vec3<f32>(0.0);
    var t_here = t0;
    for (var i = 0; i < DUST_STEPS; i = i + 1) {
        if t_here > t1 {
            break;
        }
        let h = hash34(cell + vec3<f32>(17.0, 59.0, 113.0));
        let h2 = hash34(cell.zxy + vec3<f32>(71.0, 3.0, 37.0));
        // a mote's place in its cell, wandering a little sideways and
        // rising at its own pace, and how far through its rise it is
        let life = fract(h2.x + time * (0.08 + 0.14 * h2.y));
        let wobble = vec2<f32>(
            sin(time * (0.6 + 0.8 * h2.z) + 6.283 * h.w),
            cos(time * (0.5 + 0.7 * h2.w) + 6.283 * h.z),
        ) * 0.07;
        let inner = vec3<f32>(
            mix(DUST_MARGIN + 0.07, 1.0 - DUST_MARGIN - 0.07, h.y) + wobble.x,
            mix(DUST_MARGIN + 0.07, 1.0 - DUST_MARGIN - 0.07, h.z) + wobble.y,
            mix(1.0 - DUST_MARGIN, DUST_MARGIN, life),
        );
        let local = (cell + inner) * DUST_CELL - vec3<f32>(0.0, 0.0, scroll);
        let along = local.z / length_m;
        let radius = mix(beam.top.w, beam.foot.w, clamp(along, 0.0, 1.0)) * width;
        let rr = length(local.xy) / max(radius, 1e-3);
        // more near the axis, and kicked up over the ground
        let kick = smoothstep(length_m - DUST_KICK_M, length_m, local.z) * (1.0 - smoothstep(0.55, 1.0, rr));
        let chance = mix(DUST_EDGE, DUST_CORE, exp(-rr * rr / 0.18)) + DUST_GROUND * kick;
        if along > 0.0 && along < 1.0 && rr < 1.0 && h.x < chance * beam.look.w {
            let at = top + u * local.x + v * local.y + axis * local.z;
            let p = to_pixel(at);
            if p.z > 0.3 {
                // 1 to 3 pixels, most of them 1; no wider than its cell lets it be
                let pick = fract(h.x * 13.7 + h2.w);
                var size = select(select(1.0, 2.0, pick > 0.62), 3.0, pick > 0.9);
                let fits = floor(DUST_MARGIN * DUST_CELL / (pix_at_1m * p.z * 0.75));
                size = clamp(min(size, fits), 1.0, 3.0);
                let lo = floor(p.xy - size * 0.5 + 0.5);
                let hit = all(pixel >= lo) && all(pixel < lo + size);
                if hit {
                    // varied, twinkling, fading in and out over its rise
                    let twinkle = 0.7 + 0.3 * sin(time * (1.2 + 2.6 * h2.z) + 6.283 * h2.y);
                    let fade = sin(3.14159 * life);
                    let bright = mix(0.35, 1.0, h.w * h.w) * twinkle * fade;
                    // the beam's light where it is, half to white
                    let tint = mix(beam.top.rgb, beam.foot.rgb, smoothstep(0.05, 0.95, along));
                    light = light + mix(tint, vec3<f32>(1.0), 0.5) * bright;
                }
            }
        }
        // the next cell the ray enters
        if t_next.x < t_next.y && t_next.x < t_next.z {
            t_here = t_next.x;
            t_next.x = t_next.x + t_delta.x;
            cell.x = cell.x + step_dir.x;
        } else if t_next.y < t_next.z {
            t_here = t_next.y;
            t_next.y = t_next.y + t_delta.y;
            cell.y = cell.y + step_dir.y;
        } else {
            t_here = t_next.z;
            t_next.z = t_next.z + t_delta.z;
            cell.z = cell.z + step_dir.z;
        }
    }
    return light * DUST_GAIN;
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
    // teal-white at the well, warming to pale yellow at the ground
    let colour = mix(beam.top.rgb, beam.foot.rgb, smoothstep(0.05, 0.95, along));
    // its source: the well, bright, the light pouring out of the opening
    let source = exp(-along * length_m / 1.4) * 3.0 * beam.look.w;
    let light = (depth * slant + core * 0.5) * (1.0 + source);
    // the dust lifted in it (design 37): crisp motes, rising
    var motes = vec3<f32>(0.0);
    if beam.look.w > 0.0 {
        motes = dust(in.clip.xy, eye, ray, in.top, axis, length_m, in.width);
    }
    return vec4<f32>((colour * light + motes) * beam.look.x, 0.0);
}
