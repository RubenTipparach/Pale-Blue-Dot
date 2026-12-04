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
#import pbd::beam::{BeamCone, BeamScreen, beam_eye_inside, beam_haze, beam_dust}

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

@fragment
fn fragment(in: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // the pool on the ground: a round glow, brightest at its middle
    if beam.look.y > 0.5 {
        let d = length(in.uv - vec2<f32>(0.5)) * 2.0;
        let a = pow(clamp(1.0 - d, 0.0, 1.0), 2.2);
        return vec4<f32>(beam.foot.rgb * a * beam.look.x, 0.0);
    }
    var cone: BeamCone;
    cone.top = in.top;
    cone.bottom = in.bottom;
    cone.top_r = beam.top.w * in.width;
    cone.foot_r = beam.foot.w * in.width;
    cone.top_rgb = beam.top.rgb;
    cone.foot_rgb = beam.foot.rgb;
    cone.look = beam.look;
    let eye = view.world_position;
    let ray = normalize(in.world - eye);
    // One sample a pixel: from outside the cone its near faces, which stand
    // in front of whatever is in the light, so the light between the eye and
    // it is drawn over it; from inside, its far faces.
    if front == beam_eye_inside(eye, cone) {
        return vec4<f32>(0.0);
    }
    // the dust lifted in it (design 37): crisp motes, rising
    var screen: BeamScreen;
    screen.clip_from_frame = view.clip_from_world;
    screen.viewport = view.viewport;
    screen.pix_at_1m = 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
    screen.time = globals.time;
    let motes = beam_dust(in.clip.xy, eye, ray, cone, screen, 1.0e9);
    return vec4<f32>(beam_haze(eye, ray, cone) + motes, 0.0);
}
