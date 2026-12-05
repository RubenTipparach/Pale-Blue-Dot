// A world seen from afar (`intro-cutscene` design 31): its sphere in the map
// baked from its own ground (`desktop/body_albedo.rs`), lit as the terrain
// is lit, in the terrain's own units (`field_lit.wgsl`'s new model: the star
// after no air, `SUN_NOW`, on what faces it, over the ambient floor), not by
// Bevy's picture of a 15,000 lux sun, which drew a far world several times
// brighter than the same ground up close.
//
// And its screen-door (owner, 2026-12-03: "fade ins have a fixed time, not
// distance based"): `look.x` is the share of it gone, 0 whole to 1 gone; a
// pixel whose threshold (the terrain's own `bayer4`) is under it is not
// drawn, so the planet behind shows there. `look.y` is the share of the star
// it sees past the world that shades it (`system::sunlight_past`), 1 in full
// sun.
//
// And its clouds (`intro-cutscene` design 40): `cloud_map` is the live puffs
// as seen from above (`desktop/far_clouds.rs`: r their cover, g how
// storm-grey), laid as the albedo is, and drawn over the ground lit as a
// puff's top is lit (`cloud_puff_fragment`: the sun on a cloud, wrapped by
// `clouds.y`, at `clouds.z`, and the sky's light on it at `clouds.w`), by
// the key light's way and share. `clouds.x` is one while it has a
// map.

#import pbd::clouds::{cloud_sunlight, cloud_sky_light}
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    mesh_view_bindings::{lights, view},
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::main_pass_post_lighting_processing,
}
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> look: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> clouds: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var cloud_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud_sampler: sampler;
// A lit city's glow at night under its clouds, rgb (`intro-cutscene` design
// 52): the live puffs' `view.city_air`, zero on every world without one.
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> city: vec4<f32>;
// The world's own fog (design 52 round 2): x its extinction at the ground
// per m, y its fall-off m, and its colour; as `water.wgsl`'s `world_fog`
// draws it on the live planet, here through a flat layer along the view.
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var<uniform> fog: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var<uniform> fog_colour: vec4<f32>;
// The sky's light on level ground, clear (0..8) then under a full deck
// (9..17), at nine heights of the sun from FAR_SKY_E.x to .y; and x the
// cloud's shadow on the sun, y the overcast's dimming of the sky, z one once
// set (`intro-cutscene` design 58: the terrain's own terms).
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> sky: array<vec4<f32>, 18>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> light: vec4<f32>;
const FAR_SKY_E = vec2<f32>(-0.25, 1.0);
// `planet_surface.wgsl`'s `sun_air` (`pbd_core::sky_light::sun_air`): the sun
// after the air it came through at its height over the ground (a test holds
// the constants).
const SKY_TAU = vec3<f32>(0.040, 0.100, 0.240);
const SKY_TAU_M = 0.07;
const SUN_NORM = vec3<f32>(0.880787, 0.821865, 0.699257);
fn airmass(e: f32) -> f32 {
    let h = asin(clamp(e, 0.0, 1.0));
    return 1.0/(sin(h) + 0.50572*pow(h*57.29578 + 6.07995, -1.6364));
}
fn sun_air(e: f32) -> vec3<f32> {
    let t = exp(-(SKY_TAU + SKY_TAU_M)*airmass(e));
    return t/SUN_NORM*SUN_NOW*smoothstep(-0.02, 0.01, e);
}
fn sky_fill(e: f32, deck: f32) -> vec3<f32> {
    let x = clamp((e - FAR_SKY_E.x)/(FAR_SKY_E.y - FAR_SKY_E.x), 0.0, 1.0)*8.0;
    let k = min(u32(floor(x)), 7u);
    let t = x - f32(k);
    let clear = mix(sky[k].rgb, sky[k + 1u].rgb, t);
    let full = mix(sky[9u + k].rgb, sky[10u + k].rgb, t);
    return mix(clear, full, deck);
}
// How much of the city's glow the fog takes at night (`water.wgsl`'s).
const WORLD_FOG_CITY: f32 = 0.35;

// A puff's top is the height its light is reckoned at, m over the sea: the
// layer's middle (`sky::CLOUD_THICKNESS` 450 m, over its base 300 m up).
const CLOUD_TOP_M: f32 = 525.0;
// A puff's mean shade seen from above (`cloud_puff_fragment`'s `body` and
// `shadow` over the disc of a low billboard, its middle about 150 m over the
// base): its grey base and the shade under its billows, averaged.
const PUFF_SHADE: f32 = 0.5;

// `pbd_core::sky_light::SUN_NOW` and `AMBIENT_FLOOR`, as `field_lit.wgsl`
// has them (a test holds them).
const SUN_NOW = vec3<f32>(1.12, 1.03, 0.87);
const AMBIENT_FLOOR = vec3<f32>(0.006, 0.008, 0.011);

fn bayer4(pixel: vec2<f32>) -> f32 {
    let p = vec2<u32>(pixel) & vec2<u32>(3u);
    let m = array<u32,16>(0u,8u,2u,10u, 12u,4u,14u,6u, 3u,11u,1u,9u, 15u,7u,13u,5u);
    return (f32(m[p.y*4u + p.x]) + 0.5)/16.0;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    if bayer4(in.position.xy) < look.x {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    let albedo = pbr_input.material.base_color.rgb;
    var sun = vec3<f32>(0.0);
    var facing = 0.0;
    if lights.n_directional_lights > 0u {
        // the scene's key light: its way and its colour (a far system's
        // star's), at the terrain's strength
        let key = lights.directional_lights[0];
        let c = key.color.rgb;
        let tint = c / max(max(c.r, c.g), max(c.b, 1e-6));
        facing = dot(pbr_input.N, normalize(key.direction_to_light));
        sun = SUN_NOW * tint * max(facing, 0.0) * look.y;
    }
    // `intro-cutscene` design 58: lit as the ground under it is, the sun
    // after its air, cut by the cloud over the place, and the sky's light by
    // the deck there (`planet_surface.wgsl`'s cap: `sun_air`, `cloud_sun`,
    // `sh_irradiance`).
    var fill = vec3<f32>(0.0);
    if light.z > 0.5 && light.z < 1.5 && lights.n_directional_lights > 0u {
        let key = lights.directional_lights[0];
        let c = key.color.rgb;
        let tint = c / max(max(c.r, c.g), max(c.b, 1e-6));
        var cover = 0.0;
        if clouds.x > 0.5 {
            cover = clamp(textureSample(cloud_map, cloud_sampler, in.uv).r, 0.0, 1.0);
        }
        sun = sun_air(facing) * tint * max(facing, 0.0) * look.y * (1.0 - light.x*cover);
        fill = sky_fill(facing, cover) * look.y;
    }
    // a night side's lit windows and its sea's lights (design 52: its night
    // map, baked from its own ground as the terrain's painted night field
    // draws it, `body_albedo::bake_night`), by the night's share as the
    // terrain pass burns them
    let night = 1.0 - smoothstep(-0.12, 0.06, facing);
    var colour = albedo * (sun + fill + AMBIENT_FLOOR) + pbr_input.material.emissive.rgb * night;
    if clouds.x > 0.5 {
        let cloud = textureSample(cloud_map, cloud_sampler, in.uv);
        let cover = clamp(cloud.r, 0.0, 1.0);
        let white = mix(1.0, 0.55, clamp(cloud.g, 0.0, 1.0));
        let wrap = clouds.y;
        let diffuse = clamp((facing + wrap)/(1.0 + wrap), 0.0, 1.0);
        // the live puffs' own sun and sky (not the far star's tint: up close
        // they are lit by the engine's sun, `cloud_sunlight`)
        let lit = (cloud_sunlight(facing, CLOUD_TOP_M) * clouds.z * 1.6 * (diffuse + 0.25)
                + cloud_sky_light(facing, cover) * clouds.w) * look.y * white * PUFF_SHADE
            + AMBIENT_FLOOR * white
            // the city under it at night, through the smog as the live
            // puffs take it (`mix(1.0, 0.6, h)` up a puff: 0.8 its mean)
            + city.rgb * night * white * 0.8;
        colour = mix(colour, lit, cover);
    }
    // the world's own fog over all of it, the land and the sea alike: the
    // layer's optical depth along the view (its vertical depth over the
    // view's slant), lit by its star by day and by the city by night
    if fog.x > 0.0 {
        let toward = normalize(view.world_position - in.world_position.xyz);
        let slant = max(dot(pbr_input.N, toward), 0.05);
        let kept = exp(-fog.x*fog.y/slant);
        let day = smoothstep(-0.1, 0.25, facing);
        let tint = fog_colour.rgb*mix(0.06, 1.0, day) + city.rgb*WORLD_FOG_CITY*(1.0 - day);
        colour = colour*kept + tint*(1.0 - kept);
    }
    out.color = vec4<f32>(colour, pbr_input.material.base_color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
