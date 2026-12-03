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

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    mesh_view_bindings::lights,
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
    if lights.n_directional_lights > 0u {
        // the scene's key light: its way and its colour (a far system's
        // star's), at the terrain's strength
        let key = lights.directional_lights[0];
        let c = key.color.rgb;
        let tint = c / max(max(c.r, c.g), max(c.b, 1e-6));
        sun = SUN_NOW * tint * max(dot(pbr_input.N, normalize(key.direction_to_light)), 0.0) * look.y;
    }
    // a night side's lit windows (`map_metropoline_glow`), as the terrain
    // pass adds a glow
    out.color = vec4<f32>(albedo * (sun + AMBIENT_FLOOR) + pbr_input.material.emissive.rgb,
        pbr_input.material.base_color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
