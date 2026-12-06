// A lit thing the terrain pass does not draw - a town, the ship, a fish
// school, the float - taking the terrain's light field (`lamps-and-lanterns`
// decision 10) and the sun's shadow (`sun-shadows` decision 4).
//
// Two looks, by `field.look.x`:
// - **As the terrain is lit** (a town's pieces, `sun-shadows` decision 7):
//   the albedo in the terrain's own fill and sun, with the terrain's numbers,
//   so a house wall and the cliff beside it are one light. The fill is the
//   sky's share where the thing stands: the field's sky times `look.y`, one
//   outdoors and a room's own share indoors.
// - **Bevy's PBR picture** (a craft, a fish), kept where the sun reaches and
//   giving way to the albedo in the terrain's fill where it does not.
//
// Either way the sun reaches only where it is up, the sky reaches, and the
// cascades see it, and the lamps' warm light is added, both read off the
// field at the eight corners of the mesh's bounds and blended across them,
// or, on a town's outside, off the field baked into each vertex.
// The constants are the terrain shader's, and `the_field_lit_shader_carries_
// the_terrain_light_constants` holds both copies to `pbd_core::light`.
//
// Every mesh of a base material shares one material (`crab-breeze-lessons`
// rank 2): what differs from mesh to mesh is its row of `rows`, found by its
// `MeshTag`, and its room lights in `room`; what is the same for all is
// `scene`. All three are written in place each frame.

#import bevy_pbr::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_functions,
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import pbd::sun_shadow::{SunCascades, sun_shadow_soft}
#import bevy_pbr::mesh_view_bindings::{view, globals}
#endif

// What every field-lit mesh reads alike.
struct Scene {
    // The planet's centre in the render frame, and the way to the sun.
    centre: vec4<f32>,
    sun: vec4<f32>,
    // `lighting-model`: x one for the new model, y the cover, z a lamp's glow,
    // w the sun's apparent radius as a tangent (L3);
    // the sky's SH (L2), clear then under a full deck.
    model: vec4<f32>,
    sky_sh: array<vec4<f32>, 18>,
    // `glowing-mushrooms`: the carried lights, two a light (`carried_light`).
    carried: array<vec4<f32>, 8>,
    // `player-building` B11: architecture mode's cutaway, the site's up and
    // the cut's radius, then the way beyond the site and the storey's
    // ceiling; zero when off (`build_view::Cutaway`).
    cut: array<vec4<f32>, 2>,
    // `memory-leak`: the reef's surge clock (x), read by `sway_vertex.wgsl`.
    sway: vec4<f32>,
    // `moonlight`: the first moon's way (w one while the cascades are its),
    // its light (w its spread), then the second's.
    moons: array<vec4<f32>, 4>,
}

// How far round the site the cutaway cuts (`build_view::CUT_REACH_M`).
const CUT_REACH_M: f32 = 40.0;

// One mesh's own row.
struct Field {
    // The mesh's bounds in the render frame; high.w one where its faces are
    // never seen through sea (`DryUnderSea`).
    low: vec4<f32>,
    high: vec4<f32>,
    // x how far it has faded out; on a town's outside (z one) y how far it
    // has blended from the bake before to the one it carries; w a
    // cross-fade's share (`CrossFaded`: 0..1 leaving, less two coming).
    fade: vec4<f32>,
    // The field at the bounds' eight corners, corner `x + 2y + 4z`: sky in
    // `sky[i / 4][i % 4]`, block in `block[i / 4][i % 4]`, each 0..1.
    sky: array<vec4<f32>, 2>,
    block: array<vec4<f32>, 2>,
    // x one where it is lit as the terrain is; y the share of the sky that
    // reaches it (one outdoors); z the sun bounced round a room.
    look: vec4<f32>,
    // x the first of its room lights in `room`, y how many.
    lights: vec4<f32>,
    // A swimmer's body wave and tint (`baked-models` design 7), read by
    // `swim_vertex.wgsl`: phase, amplitude, bend, carried; rgb, carried.
    swim: vec4<f32>,
    tint: vec4<f32>,
    // A site's piece being struck (`hammers` design 0, `Assembling`): x the
    // share of it shown, y its noise's seed, z one where the row carries it.
    build: vec4<f32>,
    // Over a world (`Aloft`, `InOrbit`; `intro-cutscene` design 31): the
    // star's light it sees past the world and its air, rgb, w one where the
    // row carries it; then the city's glow from below, rgb.
    aloft: array<vec4<f32>, 2>,
}

// A building's own light (`cities-in-the-world` decision 7a): where, in the
// planet's frame, and how far; colour times power, w one for a candle; the
// band of height round it that it lights.
struct RoomLight {
    at: vec4<f32>,
    colour: vec4<f32>,
    span: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<storage, read> scene: Scene;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<storage, read> rows: array<Field>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var<storage, read> room: array<RoomLight>;
// This fragment's mesh's row, read once at the top of `fragment`.
var<private> field: Field;
#ifndef PREPASS_PIPELINE
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var sun_map: texture_depth_2d_array;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var sun_cmp: sampler_comparison;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<storage, read> sun_cascades: SunCascades;
#endif

const AMBIENT_FLOOR: f32 = 0.05;
const NIGHT_FILL: f32 = 0.12;
const SKY_FILL: vec3<f32> = vec3<f32>(0.16, 0.21, 0.27);
const TORCH_TINT: vec3<f32> = vec3<f32>(1.00, 0.70, 0.30);
const TORCH_GAIN: f32 = 1.25;
// The terrain's sun, and the paler fill it gives a wall (`planet_surface.wgsl`,
// kinds 1 and 4): a wall faces the whole sky's edge, a cap only its top.
const SUN_TINT: vec3<f32> = vec3<f32>(1.12, 1.03, 0.87);
const WALL_FILL: vec3<f32> = vec3<f32>(0.30, 0.32, 0.34);
const WALL_NIGHT: f32 = 0.20;
const WALL_GAIN: f32 = 0.95;
// A room's own light: the sun that came in by its door and windows and
// bounced round it off the floor and the walls, warm, as much of it as the
// room's share of the sky lets in and the sun's height puts on the ground
// (`sun-shadows` decision 7). Times `look.z`.
const ROOM_BOUNCE: vec3<f32> = vec3<f32>(0.30, 0.24, 0.16);
// How a building's own light weighs against the sky's fill: the mockup's
// own, as its block light is added to its hemisphere's. At half, a room at
// 22:30 stayed in the deep orange under the tonemapper's shoulder where the
// mockup's is a warm tan (`docs/screenshots/sun-shadows`).
const ROOM_LIGHT_GAIN: f32 = 1.0;
// Metres a room light's band of height is widened by on both edges:
// `pbd_core::settlement::pieces::BAND_SLACK_M` (`roof-speckle`).
const BAND_SLACK: f32 = 0.05;

// What a building's own fires and candles lay on a room face at `body`
// facing `n` (`cities-in-the-world` decision 7a, the mockup's `blockLighter`):
// each within its reach and its storey, the fires burning all day and
// brighter at night, the candles only by night. A face turned away still
// takes the 0.3 share, the light off the room's walls (design, "Finding: the
// stair towers have no light"): the underside of a tread over a sconce.
fn room_lights(body: vec3<f32>, n: vec3<f32>, night: f32) -> vec3<f32> {
    let fire = 0.9 + 0.3 * night;
    let candle = 1.8 * clamp((night - 0.25) / 0.35, 0.0, 1.0);
    var sum = vec3<f32>(0.0);
    let count = min(u32(field.lights.y), 24u);
    let first = u32(field.lights.x);
    for (var i = 0u; i < count; i++) {
        let light = room[first + i];
        let at = light.at;
        let to = at.xyz - body;
        let d = length(to);
        if d >= at.w {
            continue;
        }
        let rise = dot(body - at.xyz, normalize(at.xyz));
        let span = light.span;
        // Widened by `BAND_SLACK`, so a face built on an edge is wholly in
        // (`roof-speckle`): `rise` steps every half millimetre this far from
        // the centre, and an edge on a face flipped it pixel by pixel.
        if rise < span.x - BAND_SLACK || rise > span.y + BAND_SLACK {
            continue;
        }
        let facing = dot(to, n) / max(d, 1e-3);
        let q = 1.0 - (d / at.w) * (d / at.w);
        let f = q * q * (0.3 + 0.7 * max(facing, 0.0)) * d * d / (d * d + 0.36);
        let c = light.colour;
        sum += c.rgb * (f * select(fire, candle, c.w > 0.5));
    }
    return sum * ROOM_LIGHT_GAIN;
}

fn lamp_strength(level: f32) -> f32 {
    let f = clamp(level, 0.0, 1.0);
    let g = f * (2.0 - f);
    return g * g;
}

// How much of a lamp's light shows where the sun reaches (`lamps-and-
// lanterns` decision 15, survey L4): none in the open at noon, all of it in
// shade, indoors and at night. `light::lamp_share` in the core, word for word.
fn lamp_share(sky: f32, daylight: f32) -> f32 {
    return 1.0 - clamp(daylight, 0.0, 1.0) * clamp(sky, 0.0, 1.0);
}

// `glowing-mushrooms` design 8: the lights players carry (`carried_light.rs`),
// at most CARRIED_LIGHTS, two vec4s each: where (planet frame, w its reach,
// zero ending the list), then its colour times strength. Each is a lamp's
// windowed inverse square and N.L (`lamp_bake::falloff`) from its exact
// position, with no shadow, times a torch's gain; the same in every shader
// that takes it, which a test holds.
const CARRIED_LIGHTS: u32 = 4u;
const CARRIED_GAIN: f32 = 3.0;
fn carried_light(lights: array<vec4<f32>, 8>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < CARRIED_LIGHTS; i++) {
        let at = lights[2u*i];
        if at.w <= 0.0 { break; }
        let to = at.xyz - p;
        let d = max(length(to), 1e-3);
        let nl = dot(n, to/d);
        if d > at.w || nl <= 0.0 { continue; }
        let w = max(1.0 - pow(d/at.w, 4.0), 0.0);
        sum += lights[2u*i + 1u].rgb*(nl*w*w/(1.0 + (d/2.2)*(d/2.2))*CARRIED_GAIN);
    }
    return sum;
}

// One channel at a point in the bounds, blended across the eight corners.
fn blend(corners: array<vec4<f32>, 2>, t: vec3<f32>) -> f32 {
    let x00 = mix(corners[0].x, corners[0].y, t.x);
    let x10 = mix(corners[0].z, corners[0].w, t.x);
    let x01 = mix(corners[1].x, corners[1].y, t.x);
    let x11 = mix(corners[1].z, corners[1].w, t.x);
    return mix(mix(x00, x10, t.y), mix(x01, x11, t.y), t.z);
}

// A site's piece fading in as it is struck (`hammers` design 0, M36's
// Hammer tab): a fixed value noise per piece on a 1/16 m grid in its own
// space (the textures' texel), seeded per piece, 0..1. A fragment whose
// noise is over the share shown is not drawn, so the piece fills in pixel
// by pixel, stroke by stroke, and is whole on its last.
fn build_hash(p0: vec3<f32>, seed: f32) -> f32 {
    var p = fract(p0 * 0.3183099 + vec3<f32>(0.71, 0.113, 0.419) + seed);
    p = p * 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
fn build_value(p: vec3<f32>, seed: f32) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    let x00 = mix(build_hash(i, seed), build_hash(i + vec3<f32>(1.0, 0.0, 0.0), seed), f.x);
    let x10 = mix(build_hash(i + vec3<f32>(0.0, 1.0, 0.0), seed), build_hash(i + vec3<f32>(1.0, 1.0, 0.0), seed), f.x);
    let x01 = mix(build_hash(i + vec3<f32>(0.0, 0.0, 1.0), seed), build_hash(i + vec3<f32>(1.0, 0.0, 1.0), seed), f.x);
    let x11 = mix(build_hash(i + vec3<f32>(0.0, 1.0, 1.0), seed), build_hash(i + vec3<f32>(1.0, 1.0, 1.0), seed), f.x);
    return mix(mix(x00, x10, f.y), mix(x01, x11, f.y), f.z);
}
fn build_noise(at: vec3<f32>, seed: f32) -> f32 {
    let cell = floor(at * 16.0);
    let q = (cell + 0.5) / 16.0;
    let n = 0.6 * build_value(q * 3.1, seed) + 0.28 * build_value(q * 7.3 + 4.1, seed)
        + 0.12 * build_hash(cell, seed);
    return clamp((n - 0.24) / 0.52, 0.0, 0.999);
}
// The warm edge along the front of a piece fading in, and how strongly.
const BUILD_EDGE: vec3<f32> = vec3<f32>(1.0, 0.55, 0.22);
const BUILD_EDGE_GAIN: f32 = 0.55;

// An ordered 4 x 4 Bayer threshold for a pixel, 0..1: the terrain's own
// screen-door mask (`planet_surface.wgsl`, `detail-fade`), which a test holds
// the two shaders to.
fn bayer4(pixel: vec2<f32>) -> f32 {
    let p = vec2<u32>(pixel) & vec2<u32>(3u);
    let m = array<u32,16>(0u,8u,2u,10u, 12u,4u,14u,6u, 3u,11u,1u,9u, 15u,7u,13u,5u);
    return (f32(m[p.y*4u + p.x]) + 0.5)/16.0;
}

// `lighting-model` L1 + L2, as `planet_surface.wgsl` has them (a test holds
// the constants to `pbd_core::sky_light`).
const SKY_TAU = vec3<f32>(0.040, 0.100, 0.240);
const SKY_TAU_M = 0.07;
const SUN_NOW = vec3<f32>(1.12, 1.03, 0.87);
const SUN_NORM = vec3<f32>(0.880787, 0.821865, 0.699257);
fn airmass(e: f32) -> f32 {
    let h = asin(clamp(e, 0.0, 1.0));
    return 1.0/(sin(h) + 0.50572*pow(h*57.29578 + 6.07995, -1.6364));
}
fn sun_air(e: f32) -> vec3<f32> {
    let t = exp(-(SKY_TAU + SKY_TAU_M)*airmass(e));
    // yzw: the world's star's tint (`intro-cutscene` 23y; ones on Tenebris).
    return t/SUN_NORM*SUN_NOW*smoothstep(-0.02, 0.01, e)*scene.sway.yzw;
}
// `lighting-model` L5: the sky's RADIANCE toward a world direction, the same
// nine coefficients with each band un-convolved (1, 3/2, 4): what a metal or
// a pane mirrors. Under the horizon it sees the ground, dimmed.
fn sky_radiance(d_world: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, deck: f32) -> vec3<f32> {
    let below = dot(d_world, up) < 0.0;
    let d = normalize(d_world - up*min(dot(d_world, up), 0.0));
    var sx = sun - up*dot(sun, up);
    let l = length(sx);
    let ax = select(normalize(cross(up, vec3(0.0, 0.0, 1.0)) + vec3(1e-4, 0.0, 0.0)), sx/l, l > 1e-4);
    let az = cross(ax, up);
    let x = dot(d, ax); let y = dot(d, up); let z = dot(d, az);
    let b = array<f32, 9>(0.282095, 1.5*0.488603*y, 1.5*0.488603*z, 1.5*0.488603*x,
        4.0*1.092548*x*y, 4.0*1.092548*y*z, 4.0*0.315392*(3.0*z*z - 1.0), 4.0*1.092548*x*z,
        4.0*0.546274*(x*x - y*y));
    var e = vec3<f32>(0.0);
    for (var k = 0u; k < 9u; k++) {
        e += mix(scene.sky_sh[k].xyz, scene.sky_sh[k + 9u].xyz, deck)*b[k];
    }
    return max(e, vec3(0.0))*select(1.0, 0.35, below);
}
// L5: what a PBR surface mirrors, as the probe would give it: the sky's
// radiance along the reflected ray, blurred toward the sky's light from all
// round as the surface roughens, through Fresnel (Schlick, the roughness'
// fall-off), shut out as far as the field says the sky does not reach.
fn sky_specular(n: vec3<f32>, v: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, deck: f32,
                base: vec3<f32>, metallic: f32, roughness: f32, open: f32) -> vec3<f32> {
    let r = reflect(-v, n);
    let sharp = sky_radiance(r, up, sun, deck);
    let soft = sky_irradiance(r, up, sun, deck);
    let env = mix(sharp, soft, clamp(roughness*1.4, 0.0, 1.0));
    let f0 = mix(vec3(0.04), base, metallic);
    let nv = clamp(dot(n, v), 1e-3, 1.0);
    let fresnel = f0 + (max(vec3(1.0 - roughness), f0) - f0)*pow(1.0 - nv, 5.0);
    return env*fresnel*open;
}
fn sky_irradiance(n_world: vec3<f32>, up: vec3<f32>, sun: vec3<f32>, deck: f32) -> vec3<f32> {
    var sx = sun - up*dot(sun, up);
    let l = length(sx);
    let ax = select(normalize(cross(up, vec3(0.0, 0.0, 1.0)) + vec3(1e-4, 0.0, 0.0)), sx/l, l > 1e-4);
    let az = cross(ax, up);
    let x = dot(n_world, ax); let y = dot(n_world, up); let z = dot(n_world, az);
    let b = array<f32, 9>(0.282095, 0.488603*y, 0.488603*z, 0.488603*x,
        1.092548*x*y, 1.092548*y*z, 0.315392*(3.0*z*z - 1.0), 1.092548*x*z, 0.546274*(x*x - y*y));
    var e = vec3<f32>(0.0);
    for (var k = 0u; k < 9u; k++) {
        e += mix(scene.sky_sh[k].xyz, scene.sky_sh[k + 9u].xyz, deck)*b[k];
    }
    return max(e, vec3(0.0));
}

// A city building's district light (`intro-cutscene` design 52), carried in
// its u's whole `DISTRICT_U`s (`ecumenopolis::district_code`; its own u lies
// well within half of one and its textures repeat, so no texel moves): one
// plus its palette times `DISTRICT_LEVELS` plus its level's step (0.6 to
// 1.4), zero for none. `pbd_core::ecumenopolis`'s palette; a test holds them.
const DISTRICT_U: f32 = 64.0;
const DISTRICT_LEVELS: i32 = 16;
const DISTRICT_PALETTE = array<vec3<f32>, 5>(
    vec3<f32>(1.00, 1.00, 1.00), vec3<f32>(1.20, 0.80, 0.55), vec3<f32>(0.85, 1.05, 1.40),
    vec3<f32>(0.50, 1.10, 1.90), vec3<f32>(1.30, 0.65, 1.25));
fn district_glow(u: f32) -> vec3<f32> {
    let code = i32(round(u/DISTRICT_U));
    if code <= 0 { return vec3<f32>(1.0); }
    let c = code - 1;
    let level = 0.6 + 0.8*f32(c % DISTRICT_LEVELS)/f32(DISTRICT_LEVELS - 1);
    return DISTRICT_PALETTE[min(c/DISTRICT_LEVELS, 4)]*level;
}

// How much of the city's glow from below a face takes: all of it facing
// down, half facing across, none facing up (`intro-cutscene` design 31).
fn base_glow_weight(n: vec3<f32>, up: vec3<f32>) -> f32 {
    return clamp(0.5 - 0.5 * dot(n, up), 0.0, 1.0);
}

// A ring of running lights (`field_light::RunningLights`, intro-cutscene
// 34): `RUN_LAMPS_PER_U` lamps to a unit of u round the ring, every
// `RUN_GROUP`th lit full and running on at `RUN_LAMPS_S` lamps a second, the
// rest at `RUN_REST` of it; by whole lamps, so each lamp is one light.
const RUN_LAMPS_PER_U: f32 = 4.0;
const RUN_GROUP: f32 = 6.0;
const RUN_LAMPS_S: f32 = 3.0;
const RUN_REST: f32 = 0.35;
#ifndef PREPASS_PIPELINE
fn running(u: f32) -> f32 {
    let lamp = floor(u * RUN_LAMPS_PER_U);
    let head = floor(globals.time * RUN_LAMPS_S);
    let p = (lamp - head) - RUN_GROUP * floor((lamp - head) / RUN_GROUP);
    // the head full, the one behind it fading, the rest at rest
    return select(select(RUN_REST, 0.6, p == 1.0), 1.0, p == 0.0);
}
#endif

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // A town fading in or out at the edge of its range (`cities-in-the-world`
    // slice 4a): drawn through the terrain's mask, never whole in one frame.
    field = rows[mesh_functions::get_tag(in.instance_index)];
    if bayer4(in.position.xy) < field.fade.x {
        discard;
    }
    // One of two meshes cross-fading in one place (`townsfolk` 15.3, a
    // face's pieces and its far card): the leaving one (w 0..1) keeps the
    // mask at or over the share, the coming one (w the share less two) the
    // rest, so every pixel is drawn by one of them.
    let crossing = field.fade.w;
    if (crossing > 0.0 && bayer4(in.position.xy) < crossing)
        || (crossing < 0.0 && bayer4(in.position.xy) >= crossing + 2.0) {
        discard;
    }
    // Architecture mode's cutaway (`player-building` B11): over the cut near
    // the site, all but what stands beyond it to the storey's ceiling. Not
    // in a prepass: what is cut casts its shadow as it did.
#ifndef PREPASS_PIPELINE
    if scene.cut[0].w > 0.0 {
        let q = in.world_position.xyz - scene.centre.xyz;
        let r = length(q);
        let up = scene.cut[0].xyz;
        let side = q - up * dot(q, up);
        let far_wall = dot(side, scene.cut[1].xyz) > 0.0 && r <= scene.cut[1].w;
        if r > scene.cut[0].w && length(side) <= CUT_REACH_M && !far_wall {
            discard;
        }
    }
#endif
    // A site's piece fading in as it is struck (`hammers` design 0): every
    // fragment whose noise is over the share shown is cut away. Not in a
    // prepass, as the cutaway's: the piece casts its shadow whole.
    var build_glow = 0.0;
#ifndef PREPASS_PIPELINE
    if field.build.z > 0.5 {
        let noise = build_noise(in.world_position.xyz - field.low.xyz, field.build.y);
        if noise > field.build.x {
            discard;
        }
        build_glow = (1.0 - smoothstep(0.0, 0.035, field.build.x - noise))
            * step(field.build.x, 0.995);
    }
#endif
    var tinted = in;
    // A lit window's colour (`intro-cutscene` design 52): a city's
    // buildings carry their district's light in their u (`district_glow`),
    // which tints the night glow and never the walls.
    var glow_tint = vec3<f32>(1.0);
#ifdef VERTEX_UVS_A
    if field.look.w > 0.5 {
        glow_tint = district_glow(in.uv.x);
    }
#endif
#ifdef VERTEX_COLORS
    // A town's outside carries light in its vertex colour (the bake before
    // the one it carries, `baked-light-ease` 7.4), never a tint.
    if field.fade.z > 0.5 {
        tinted.color = vec4<f32>(1.0);
    }
#endif
    var pbr_input = pbr_input_from_standard_material(tinted, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    // Bevy's own picture (`SceneLit`, `intro-cutscene` design 53: the far
    // saucer, lit by the scene's key light and its hull lamp), the field
    // only fading it (above).
    if field.look.x < -0.5 {
        out.color = apply_pbr_lighting(pbr_input);
        out.color = main_pass_post_lighting_processing(pbr_input, out.color);
        return out;
    }
    let span = max(field.high.xyz - field.low.xyz, vec3<f32>(1e-3));
    let t = clamp((in.world_position.xyz - field.low.xyz) / span, vec3<f32>(0.0), vec3<f32>(1.0));
    var sky = blend(field.sky, t);
    var block = blend(field.block, t);
#ifdef VERTEX_UVS_B
    // A town's outside, baked from the field vertex by vertex where its
    // face looks into the air (`cities-in-the-world`, "Finding: the stair
    // towers have no light"); the corners until it is baked.
    if in.uv_b.x >= 0.0 {
        var baked = in.uv_b;
#ifdef VERTEX_COLORS
        // Blended in from the bake it carried before, or from the corners
        // where it carried none, never swapped in a frame
        // (`baked-light-ease` 7.4): `fade.y` of the way.
        if field.fade.z > 0.5 && field.fade.y < 1.0 {
            let was = select(vec2<f32>(sky, block), in.color.xy, in.color.x >= 0.0);
            baked = mix(was, baked, field.fade.y);
        }
#endif
        sky = baked.x;
        block = baked.y;
    }
#endif
    let body = in.world_position.xyz - scene.centre.xyz;
    let up = normalize(body);
    let sun = scene.sun.xyz;
    let elevation = dot(up, sun);
    // In a sealed room (`field_light::SealedView`, `look.z` -1) no day
    // reaches: the field's sky and lamps are already none.
    let daylight = select(smoothstep(-0.13, 0.20, elevation), 0.0, field.look.z < -0.5);
    // The sun ends at the horizon (`sun-shadows` decision 5): a shadow cast
    // by a sun under it would say something false.
    let sunlight = smoothstep(-0.0145, 0.02, elevation);
    // Over a world (`Aloft`, `InOrbit`; `intro-cutscene` design 31): not the
    // local horizon's cut but the share of the star's disc the world and its
    // air leave it, per channel, from the row (`pbd_core::eclipse`). The
    // cascades are read only while the sun is over the local horizon, where
    // they were made for it. Every other row: the ground's rule, as it was.
    let aloft = field.aloft[0].w > 0.5;
    let seen = select(vec3<f32>(sunlight), field.aloft[0].xyz, aloft);
    let n = pbr_input.N;
    let facing = max(dot(n, sun), 0.0);
    var shadow = 1.0;
    if facing > 0.0 && max(seen.x, max(seen.y, seen.z)) > 0.0 && (!aloft || elevation > 0.02)
        && scene.moons[0].w < 0.5 {
        // `lighting-model` L3: `model.w` the sun's apparent radius, already
        // widened by the cover (zero: today's filter).
        shadow = sun_shadow_soft(sun_map, sun_cmp, sun_cascades, body, pbr_input.world_normal,
            scene.model.w, dot(pbr_input.world_normal, sun));
    }
    // The sun where it is up, the sky reaches and the cascades see it.
    let sun_up = seen * sky * shadow;
    // The moons (`moonlight` design 5), on the ground's rule: each by its
    // facing, cut at its own horizon, the first through the cascades while
    // they are its, through the sky that reaches and the cover.
    var moon = vec3<f32>(0.0);
    if !aloft {
        for (var k = 0u; k < 2u; k++) {
            let rgb = scene.moons[2u * k + 1u].xyz;
            let dir = scene.moons[2u * k].xyz;
            let lit_by = max(dot(n, dir), 0.0) * smoothstep(-0.0145, 0.02, dot(up, dir));
            if lit_by <= 0.0 || max(rgb.x, max(rgb.y, rgb.z)) <= 0.0 {
                continue;
            }
            var shade = 1.0;
            if k == 0u && scene.moons[0].w > 0.5 {
                shade = sun_shadow_soft(sun_map, sun_cmp, sun_cascades, body, pbr_input.world_normal,
                    scene.moons[1].w, dot(pbr_input.world_normal, dir));
            }
            moon += rgb * lit_by * shade;
        }
        moon *= sky * (1.0 - 0.85 * scene.model.y);
    }
    // The city's glow from below (design 31), on what faces down most.
    let city = base_glow_weight(n, up) * field.aloft[1].xyz;
    let base = pbr_input.material.base_color.rgb;
    var lamp = base * TORCH_TINT * (lamp_strength(block) * TORCH_GAIN)
        * lamp_share(sky * field.look.y, daylight);
    // The lights players carry, as the ground under it takes them
    // (`glowing-mushrooms` design 9): no shadow.
    if scene.carried[0].w > 0.0 {
        lamp += base * carried_light(scene.carried, body, n) * lamp_share(sky * field.look.y, daylight);
    }
    if field.look.x > 0.5 {
        // As the terrain is lit: a cap's cool fill on what faces up, a wall's
        // paler one on what faces across or down.
        let upness = clamp(dot(n, up), 0.0, 1.0);
        let fill = mix(WALL_FILL, SKY_FILL, upness);
        let night = mix(WALL_NIGHT, NIGHT_FILL, upness);
        let gain = mix(WALL_GAIN, 1.0, upness);
        let open = sky * field.look.y;
        let bounce = ROOM_BOUNCE * (field.look.z * open * sunlight * max(elevation, 0.0));
        var lit = base * (fill * max(AMBIENT_FLOOR, mix(night, 1.0, daylight) * open)
            + SUN_TINT * facing * sun_up + bounce + city) * gain;
        if scene.model.x > 0.5 {
            // The new model: the sky that is there, and the sun after the air.
            var amb = max(sky_irradiance(n, up, sun, scene.model.y) * open, vec3(0.006, 0.008, 0.011));
            if field.lights.z > 0.5 {
                // In orbit (`InOrbit`, intro-cutscene 28): by day the sky's
                // light from all round (its first band), grey, in the star's
                // colour, the same on every side; by night as before.
                let dc = mix(scene.sky_sh[0].xyz, scene.sky_sh[9].xyz, scene.model.y) * 0.282095;
                let grey = dot(max(dc, vec3(0.0)), vec3(0.2126, 0.7152, 0.0722));
                amb = mix(amb, max(vec3(grey) * scene.sway.yzw * open, vec3(0.006, 0.008, 0.011)), daylight);
            }
            // Over a world the star above the air (`sun_air` at the zenith
            // is `SUN_NOW`, its air's `1 / SUN_NORM` taken out) times what
            // the world and its air leave of it.
            let star = select(sun_air(elevation),
                field.aloft[0].xyz / SUN_NORM * SUN_NOW * scene.sway.yzw, aloft);
            lit = base * (amb + star * facing * sky * shadow + bounce + city + moon);
        }
        let own = base * room_lights(body, n, 1.0 - daylight);
        // Lit windows (`GlowsAtNight`, intro-cutscene 23y): the material's
        // emissive, its `_glow` map, burns by the night's share.
        var glow = vec3<f32>(0.0);
        if field.look.w > 0.5 {
            glow = pbr_input.material.emissive.rgb * glow_tint * (1.0 - daylight);
        }
        // Its own lights (`OwnLights`, intro-cutscene 34: the saucer's rim
        // lamps, ports and well): the emissive burns by day and by night;
        // `lights.w` 2 runs it round as a chase (`RunningLights`).
        if field.lights.w > 0.5 {
            var k = 1.0;
#ifdef VERTEX_UVS_A
            if field.lights.w > 1.5 {
                k = running(in.uv.x);
            }
#endif
            glow = pbr_input.material.emissive.rgb * k;
        }
        out.color = vec4<f32>(lit + lamp + own + glow, pbr_input.material.base_color.a);
    } else {
        out.color = apply_pbr_lighting(pbr_input);
        // Bevy's sun has no shadows and lights whatever faces it, from under
        // the horizon at night and through the rock over a cave. So its
        // picture is kept only as far as the sun reaches, as the terrain's
        // direct term is, and the rest is the albedo in the terrain's fill,
        // whose floor keeps a cave legible (`lamps-and-lanterns` decision 14).
        var ambient = base * SKY_FILL * max(AMBIENT_FLOOR, mix(NIGHT_FILL, 1.0, daylight) * sky);
        var mirrored = vec3(0.0);
        if scene.model.x > 0.5 {
            // A metal takes no diffuse light: its colour is what it mirrors.
            let metallic = pbr_input.material.metallic;
            ambient = base * (1.0 - metallic)
                * max(sky_irradiance(n, up, sun, scene.model.y) * sky, vec3(0.006, 0.008, 0.011));
            // L5: what it mirrors (the sky's own light; no probe of the land).
            mirrored = sky_specular(n, pbr_input.V, up, sun, scene.model.y, base, metallic,
                pbr_input.material.perceptual_roughness, sky);
        }
        out.color = vec4<f32>(out.color.rgb * sun_up + ambient * (vec3(1.0) - sun_up) + mirrored + lamp
            + base * city + base * (1.0 - pbr_input.material.metallic) * moon,
            out.color.a);
    }
    out.color = vec4<f32>(out.color.rgb + BUILD_EDGE * (build_glow * BUILD_EDGE_GAIN), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // A dry building under the sea's level (`DryUnderSea`, `vehicle-yards`
    // design 23): a nought alpha, as the terrain writes over a dry column,
    // so the water compose never takes a drained dock's floor and walls for
    // sea and tints them its deep colour.
    if field.high.w > 0.5 {
        out.color.a = 0.0;
    }
#endif
    return out;
}
