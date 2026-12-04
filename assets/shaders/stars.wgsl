// The stars, sized in screen pixels (`steady-stars`). Each star is six
// vertices at its centre; UV_0 is the corner in pixels (-h..h, h three times
// the star's Gaussian width), COLOR its tint times its intensity. A quad
// sized in metres was a third of a pixel for most stars and winked on and
// off as the sky turned; sized in pixels it covers the same pixels at any
// resolution or render scale, and its light is carried in the intensity.
//
// The field is at infinity (`intro-cutscene` design 53, the owner: "background
// stars should render as a projection behind every other render objects"):
// a star is a direction, turned by the field's rotation alone and projected
// with w = 0, so no translation (the eye's, a rebase's, the mesh's) moves it
// on screen, and it lies on the far plane, depth 0 in Bevy's reverse-z, behind
// every drawn thing. Only the camera's rotation and the field's turn move it.
#import bevy_pbr::mesh_functions::get_world_from_local
#import bevy_pbr::mesh_view_bindings::view

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    // The corner in pixels from the star's centre, and its Gaussian width.
    @location(0) at: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) sigma: f32,
}

// ---- star_clip
// A star's clip position: its local place taken as a direction, turned by the
// field's rotation (`field`, the mesh's world-from-local without its
// translation), projected at infinity (w = 0) and moved `corner` pixels on a
// `viewport` of that size; on the far plane (z 0).
fn star_clip(clip_from_world: mat4x4<f32>, field: mat3x3<f32>, local: vec3<f32>,
    corner: vec2<f32>, viewport: vec2<f32>) -> vec4<f32> {
    let dir = field*normalize(local);
    let clip = clip_from_world*vec4<f32>(dir, 0.0);
    return vec4<f32>(clip.xy + corner*2.0/viewport*clip.w, 0.0, clip.w);
}
// ---- end star_clip

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let m = get_world_from_local(v.instance_index);
    let field = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
    var out: VertexOutput;
    out.clip_position = star_clip(view.clip_from_world, field, v.position, v.corner,
        view.viewport.zw);
    out.at = v.corner;
    out.sigma = max(abs(v.corner.x)/3.0, 1e-3);
    out.color = v.color;
    return out;
}

// A Gaussian at least 0.8 px wide: sampled at pixel centres it sums to the
// same light wherever between them the star falls, so a star moving by a
// fraction of a pixel a frame keeps its brightness.
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let fall = exp(-dot(in.at, in.at)/(2.0*in.sigma*in.sigma));
    return vec4<f32>(in.color.rgb*fall, 1.0);
}
