// The saucer's beam as light along a ray (`intro-cutscene` design 23v, 37,
// 48): one copy of its maths, drawn by `beam.wgsl` on the cone's faces in the
// main pass and by the water's sheet (`water.wgsl`) over the sea, which is
// composed after the main pass and would otherwise cover the light in the air
// over it (design 48).
//
// Every position here is in one frame the caller names (render space for the
// beam's material, the body frame for the water), radii in metres of it.
#define_import_path pbd::beam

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

// One cone of the beam, in the caller's frame.
struct BeamCone {
    // the well's end (its source) and the ground's end of the axis
    top: vec3<f32>,
    bottom: vec3<f32>,
    // the cone's radius at each end, m
    top_r: f32,
    foot_r: f32,
    // rgb the light at the well and at the ground
    top_rgb: vec3<f32>,
    foot_rgb: vec3<f32>,
    // x brightness, y unused, z how soft the edge is (an exponent on the
    // depth of light), w how much dust drifts in it (and the well's glow)
    look: vec4<f32>,
};

// What the dust needs of the screen it is drawn on.
struct BeamScreen {
    clip_from_frame: mat4x4<f32>,
    // the framebuffer's origin and size, pixels
    viewport: vec4<f32>,
    // one pixel's width in m at one m from the eye
    pix_at_1m: f32,
    // the clock the motes rise on, s
    time: f32,
};

fn beam_hash34(p: vec3<f32>) -> vec4<f32> {
    var q = fract(vec4<f32>(p.xyzx) * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    q = q + dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx);
}

// The pixel a point lands on, framebuffer coordinates; z the clip w.
fn beam_to_pixel(p: vec3<f32>, screen: BeamScreen) -> vec3<f32> {
    let c = screen.clip_from_frame * vec4<f32>(p, 1.0);
    let ndc = c.xy / c.w;
    let px = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * screen.viewport.zw + screen.viewport.xy;
    return vec3<f32>(px, c.w);
}

// Whether the eye stands inside the cone.
fn beam_eye_inside(eye: vec3<f32>, cone: BeamCone) -> bool {
    let span = cone.top - cone.bottom;
    let length_m = max(length(span), 1e-3);
    let axis = -span / length_m;
    let s = dot(eye - cone.top, axis) / length_m;
    let off = length((eye - cone.top) - axis * s * length_m);
    let r = mix(cone.top_r, cone.foot_r, clamp(s, 0.0, 1.0));
    return s > 0.0 && s < 1.0 && off < r;
}

// The distance along the ray (from `eye`, unit `ray`) to where it first meets
// the cone (its side between the well and the ground, or its ground end), 0
// with the eye inside it, and -1 where it misses. The faces `beam.wgsl` draws
// are there, so a surface nearer than this covers the beam's light.
fn beam_entry(eye: vec3<f32>, ray: vec3<f32>, cone: BeamCone) -> f32 {
    if beam_eye_inside(eye, cone) {
        return 0.0;
    }
    let span = cone.top - cone.bottom;
    let length_m = max(length(span), 1e-3);
    let axis = -span / length_m;
    // the cone's radius at s metres down the axis from the top: r0 + k s
    let k = (cone.foot_r - cone.top_r) / length_m;
    let w = eye - cone.top;
    let wa = dot(w, axis);
    let da = dot(ray, axis);
    // |w + t d|^2 - ((w + t d).a)^2 = (r0 + k (w + t d).a)^2
    let a = 1.0 - da * da - k * k * da * da;
    let r_at = cone.top_r + k * wa;
    let b = dot(w, ray) - wa * da - k * da * r_at;
    let c = dot(w, w) - wa * wa - r_at * r_at;
    var best = -1.0;
    let disc = b * b - a * c;
    if disc >= 0.0 && abs(a) > 1e-6 {
        let sq = sqrt(disc);
        for (var i = 0; i < 2; i = i + 1) {
            let t = (-b + select(-sq, sq, i == 1)) / a;
            let s = wa + t * da;
            let r = cone.top_r + k * s;
            if t > 0.0 && s >= 0.0 && s <= length_m && r >= 0.0 && (best < 0.0 || t < best) {
                best = t;
            }
        }
    }
    // the ends' discs (the mesh's caps)
    if abs(da) > 1e-6 {
        for (var i = 0; i < 2; i = i + 1) {
            let s_end = select(0.0, length_m, i == 1);
            let t = (s_end - wa) / da;
            let p = w + ray * t;
            let r = select(cone.top_r, cone.foot_r, i == 1);
            if t > 0.0 && length(p - axis * s_end) <= r && (best < 0.0 || t < best) {
                best = t;
            }
        }
    }
    return best;
}

// The light the ray crosses in the cone, haze only (no motes): measured
// against its axis at the ray's nearest point to it, full on the axis and
// nothing at the silhouette.
fn beam_haze(eye: vec3<f32>, ray: vec3<f32>, cone: BeamCone) -> vec3<f32> {
    let span = cone.top - cone.bottom;
    let length_m = max(length(span), 1e-3);
    // down the beam, from the well
    let axis = -span / length_m;
    // the point on the ray nearest the axis, and how far it is from it
    let w0 = eye - cone.top;
    let b = dot(ray, axis);
    let d_ = dot(ray, w0);
    let e = dot(axis, w0);
    let denom = max(1.0 - b * b, 1e-4);
    let tc = max((b * e - d_) / denom, 0.0);
    let near_ray = eye + ray * tc;
    let along = clamp(dot(near_ray - cone.top, axis) / length_m, 0.0, 1.0);
    let on_axis = cone.top + axis * along * length_m;
    let off = length(near_ray - on_axis);
    // the cone's radius there
    let radius = mix(cone.top_r, cone.foot_r, along);
    let r = clamp(off / max(radius, 1e-3), 0.0, 1.0);
    // the depth of light the ray crosses: full on the axis, nothing at the edge
    let depth = pow(sqrt(max(1.0 - r * r, 0.0)), cone.look.z);
    // a ray along the beam crosses more of it (looking up it), capped
    let slant = clamp(1.0 / max(sqrt(denom), 0.5), 1.0, 1.8);
    // a soft brighter core on the axis
    let core = exp(-(r * r) / 0.06);
    // teal-white at the well, warming to pale yellow at the ground
    let colour = mix(cone.top_rgb, cone.foot_rgb, smoothstep(0.05, 0.95, along));
    // its source: the well, bright, the light pouring out of the opening
    let source = exp(-along * length_m / 1.4) * 3.0 * cone.look.w;
    return colour * (depth * slant + core * 0.5) * (1.0 + source) * cone.look.x;
}

// The motes this pixel (`frag`, framebuffer coordinates) sees, as light, on
// the ray up to `t_end` m from the eye.
fn beam_dust(frag: vec2<f32>, eye: vec3<f32>, ray: vec3<f32>, cone: BeamCone, screen: BeamScreen,
    t_end: f32) -> vec3<f32> {
    if cone.look.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let span = cone.top - cone.bottom;
    let length_m = max(length(span), 1e-3);
    let axis = -span / length_m;
    let top = cone.top;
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
    let r_max = max(cone.top_r, cone.foot_r);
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
    t1 = min(t1, t_end);
    if t1 <= t0 {
        return vec3<f32>(0.0);
    }
    let time = screen.time;
    // the grid rises: a cell's z is its index's less the scroll
    let scroll = time * DUST_RISE;
    let start = (o + d * t0 + vec3<f32>(0.0, 0.0, scroll)) / DUST_CELL;
    var cell = floor(start);
    let step_dir = sign(d);
    let inv = 1.0 / max(abs(d), vec3<f32>(1e-6));
    // ray metres to the next wall on each axis, and between walls
    var t_next = (select(start - cell, cell + 1.0 - start, step_dir > vec3<f32>(0.0))) * DUST_CELL * inv + t0;
    let t_delta = DUST_CELL * inv;
    let pixel = floor(frag);
    var light = vec3<f32>(0.0);
    var t_here = t0;
    for (var i = 0; i < DUST_STEPS; i = i + 1) {
        if t_here > t1 {
            break;
        }
        let h = beam_hash34(cell + vec3<f32>(17.0, 59.0, 113.0));
        let h2 = beam_hash34(cell.zxy + vec3<f32>(71.0, 3.0, 37.0));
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
        let radius = mix(cone.top_r, cone.foot_r, clamp(along, 0.0, 1.0));
        let rr = length(local.xy) / max(radius, 1e-3);
        // more near the axis, and kicked up over the ground
        let kick = smoothstep(length_m - DUST_KICK_M, length_m, local.z) * (1.0 - smoothstep(0.55, 1.0, rr));
        let chance = mix(DUST_EDGE, DUST_CORE, exp(-rr * rr / 0.18)) + DUST_GROUND * kick;
        if along > 0.0 && along < 1.0 && rr < 1.0 && h.x < chance * cone.look.w {
            let at = top + u * local.x + v * local.y + axis * local.z;
            let p = beam_to_pixel(at, screen);
            if p.z > 0.3 {
                // 1 to 3 pixels, most of them 1; no wider than its cell lets it be
                let pick = fract(h.x * 13.7 + h2.w);
                var size = select(select(1.0, 2.0, pick > 0.62), 3.0, pick > 0.9);
                let fits = floor(DUST_MARGIN * DUST_CELL / (screen.pix_at_1m * p.z * 0.75));
                size = clamp(min(size, fits), 1.0, 3.0);
                let lo = floor(p.xy - size * 0.5 + 0.5);
                let hit = all(pixel >= lo) && all(pixel < lo + size);
                if hit {
                    // varied, twinkling, fading in and out over its rise
                    let twinkle = 0.7 + 0.3 * sin(time * (1.2 + 2.6 * h2.z) + 6.283 * h2.y);
                    let fade = sin(3.14159 * life);
                    let bright = mix(0.35, 1.0, h.w * h.w) * twinkle * fade;
                    // the beam's light where it is, half to white
                    let tint = mix(cone.top_rgb, cone.foot_rgb, smoothstep(0.05, 0.95, along));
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
    return light * DUST_GAIN * cone.look.x;
}

// The pool on the ground: a round glow on a disc about `centre` (its plane's
// normal `normal`, its radius `radius`), at the point `p` on it.
fn beam_pool_at(p: vec3<f32>, centre: vec3<f32>, normal: vec3<f32>, radius: f32,
    colour: vec3<f32>, bright: f32) -> vec3<f32> {
    let flat = (p - centre) - normal * dot(p - centre, normal);
    let d = length(flat) / max(radius, 1e-3);
    let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.2);
    return colour * a * bright;
}
