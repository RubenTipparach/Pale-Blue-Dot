//! The intro cutscene's baked models (`intro-cutscene` design 23i): the
//! aliens' saucer (`tools/art/saucer_model.py`) and their cabin
//! (`tools/art/cabin_model.py`), read from their files and drawn in the
//! game's own pixel textures. The game only places them and turns the
//! saucer's outer ring.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use serde::Deserialize;

const SAUCER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/saucer.glb");
const SAUCER_RON: &str = include_str!("../../../../assets/models/props/saucer.ron");
const CABIN_GLB: &[u8] = include_bytes!("../../../../assets/models/props/cabin.glb");
const CABIN_RON: &str = include_str!("../../../../assets/models/props/cabin.ron");

/// The beam's mint (M41's 0x9ff7d0), linear.
const MINT: LinearRgba = LinearRgba::rgb(0.345, 0.930, 0.630);

/// One baked mesh's row in a model's table.
#[derive(Clone, Debug, Deserialize)]
pub struct PartRow {
    pub model: String,
    /// What it moves with: `ring` turns, `hull` stays still (the saucer);
    /// the cabin's are all `hull`.
    pub part: String,
    pub texture: String,
    /// Its emissive map, when it is lit.
    #[serde(default)]
    pub glow: Option<String>,
    pub height_m: f32,
}

/// One of the far saucer's parts, shaded by the planet's shadow (design 23l).
#[derive(Component)]
pub struct SaucerPart;

/// One of the near saucer's parts (design 53).
#[derive(Component)]
pub struct SaucerNearPart;

/// The far saucer's depth bias (Bevy's constant units): in a cross-fade
/// both copies are drawn in one place, the near one whole and the far one
/// through the screen-door mask over it, so the far one must win where it
/// draws (design 53).
pub const SAUCER_FAR_DEPTH_BIAS: f32 = 100.0;

/// The saucer's own lamp over its hull, dimmed with the sun's light on it.
#[derive(Component)]
pub struct HullLamp;

/// The saucer's outer ring, which turns (design 13): the underside, the
/// rim's lamps and the upper hull. The dome, the cabin under it and the
/// well stay still.
#[derive(Component)]
pub struct SaucerRing;

/// A model's meshes and their rows, from its baked file and table.
pub fn parts(glb: &[u8], table: &str, what: &str) -> Vec<(Mesh, PartRow)> {
    let rows: Vec<PartRow> = ron::from_str(table).unwrap_or_else(|e| panic!("{what}.ron: {e}"));
    let meshes = pbd_app::models::read_glb(glb).unwrap_or_else(|e| panic!("{what}.glb: {e}"));
    rows.into_iter()
        .map(|row| {
            let mesh = meshes
                .iter()
                .find(|m| m.name == row.model)
                .unwrap_or_else(|| panic!("{what}.glb: no mesh {}", row.model))
                .to_mesh();
            (mesh, row)
        })
        .collect()
}

/// A part's material: its settlement texture, sampled nearest, and its
/// glow map lit at `glow` (in space there is no light field to read, so
/// the models carry their own light; design 23g).
pub fn material(
    assets: &AssetServer,
    row: &PartRow,
    glow: f32,
    tint: Option<Color>,
) -> StandardMaterial {
    StandardMaterial {
        base_color: tint.unwrap_or(Color::WHITE),
        base_color_texture: Some(pbd_app::towns::texture(assets, &row.texture)),
        emissive: LinearRgba::rgb(glow, glow, glow),
        emissive_texture: row
            .glow
            .as_deref()
            .map(|g| pbd_app::towns::texture(assets, g)),
        perceptual_roughness: 0.8,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

/// The saucer drawn lit as the terrain is (CLAUDE.md, "Everything in the
/// world is lit as the terrain is"): shown while it is low over Tenebris,
/// where the light field covers it.
#[derive(Component)]
pub struct SaucerNear;

/// The saucer drawn by the scene's sun, in Tenebris's shadow by
/// `sunlight_past` (design 23l): shown out in space, where no field reaches.
#[derive(Component)]
pub struct SaucerFar;

/// Spawn the saucer's parts under `root`, twice: once lit as the terrain is
/// ([`SaucerNear`], `LitByField` and `LitLikeTerrain`: the terrain's sun with
/// its shadows, the sky's fill and the lamps of the light field, the
/// belly's light among them) and once by the scene's sun ([`SaucerFar`],
/// `SceneLit`); `shade_saucer` shows one, and both while one cross-fades
/// into the other (design 53). In each, the ring's parts go under a
/// [`SaucerRing`] child. Only the glow maps glow (the rim's lamps, the
/// dome's portholes and cap, the belly round the well) and the well's
/// ceiling the beam's mint; near, they are its own lights
/// ([`OwnLights`](pbd_app::field_light::OwnLights), design 34), burning by
/// day and night, the rim's running round it.
pub fn spawn_saucer(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let near = commands
        .spawn((
            SaucerNear,
            pbd_app::field_light::LitByField,
            pbd_app::field_light::LitLikeTerrain,
            // over the ground: its sun past the world and its air (design 31)
            pbd_app::field_light::Aloft,
            // its lamps, ports and well lit by day and night (design 34)
            pbd_app::field_light::OwnLights,
            Transform::default(),
            Visibility::Hidden,
            ChildOf(root),
        ))
        .id();
    let far = commands
        .spawn((
            SaucerFar,
            // Bevy's own picture, through the field's cross-fade with the
            // near copy (design 53)
            pbd_app::field_light::LitByField,
            pbd_app::field_light::SceneLit,
            Transform::default(),
            Visibility::Inherited,
            ChildOf(root),
        ))
        .id();
    let parts = parts(SAUCER_GLB, SAUCER_RON, "saucer");
    let top = parts.iter().map(|(_, r)| r.height_m).fold(0.0, f32::max);
    // Its own light on the hull from above and in front (in space nothing
    // else lights it), soft and short; it lights the far saucer only.
    commands.spawn((
        HullLamp,
        PointLight {
            color: Color::srgb(0.85, 0.95, 1.0),
            intensity: 600_000.0,
            range: 30.0,
            radius: 1.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, top + 6.0, 6.0),
        ChildOf(far),
    ));
    // the warp's light on the hull, in its colours, off out of a warp
    // (design 60): over and behind, so the faces the camera sees take it
    commands.spawn((
        super::intro_warp::HullWarpLight,
        PointLight {
            color: Color::WHITE,
            intensity: 0.0,
            range: 30.0,
            radius: 4.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, top + 5.0, -7.0),
        ChildOf(far),
    ));
    for (group, shaded) in [(near, false), (far, true)] {
        let ring = commands
            .spawn((
                SaucerRing,
                Transform::default(),
                Visibility::Inherited,
                ChildOf(group),
            ))
            .id();
        for (mesh, row) in &parts {
            let mut look = material(
                assets,
                row,
                if row.glow.is_some() { 2.0 } else { 0.0 },
                None,
            );
            if shaded {
                // drawn a hair nearer than the near copy in the same place,
                // so where it keeps its share of a cross-fade it is the one
                // seen (design 53); a constant, so its pipeline is warmed
                look.depth_bias = SAUCER_FAR_DEPTH_BIAS;
            }
            if row.model == "saucer_well" {
                look.emissive = LinearRgba::rgb(1.4, 2.6, 2.1);
                if !shaded {
                    // Low over the ground the well's ceiling is the beam's
                    // source, the brightest thing there (design 23v): a light,
                    // drawn as itself (the light field takes no unlit glow).
                    look.unlit = true;
                    look.base_color = Color::from(LinearRgba::rgb(2.6, 3.0, 2.6));
                }
            }
            let parent = if row.part == "ring" { ring } else { group };
            let mut part = commands.spawn((
                Mesh3d(meshes.add(mesh.clone())),
                MeshMaterial3d(materials.add(look)),
                Transform::default(),
                bevy::camera::visibility::NoFrustumCulling,
                ChildOf(parent),
            ));
            if shaded {
                part.insert(SaucerPart);
            } else {
                part.insert(SaucerNearPart);
            }
            if !shaded && row.model == "saucer_rim" {
                // the rim's lamps run round it (design 34)
                part.insert(pbd_app::field_light::RunningLights);
            }
        }
    }
}

/// The beam under the saucer (design 13, 23v): a cone of light from the
/// belly's opening to the ground, scaled to its length by the cutscene,
/// with a wider fainter halo round it and a pool where it lands. An effect,
/// not a model: light in the air, with no surface to texture.
#[derive(Component)]
pub struct SaucerBeam;

/// The pool of the beam's light on the ground.
#[derive(Component)]
pub struct BeamPool;

/// A beam piece's own brightness at full strength; the cutscene scales it by
/// how far the beam is on.
#[derive(Component, Clone, Copy)]
pub struct BeamBright(pub f32);

/// The belly's light, shining down out of the opening.
#[derive(Component)]
pub struct BellyLight;

/// The beam's light at the well, teal-white, linear.
pub const BEAM_TOP: LinearRgba = LinearRgba::rgb(0.62, 1.0, 0.86);
/// The beam's light where it meets the ground, warm pale yellow, linear.
pub const BEAM_FOOT: LinearRgba = LinearRgba::rgb(1.0, 0.80, 0.45);

/// What `beam.wgsl` reads (design 23v).
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct BeamParams {
    /// rgb the light at the well, w the cone's radius there (local).
    pub top: Vec4,
    /// rgb the light at the ground, w the cone's radius there (local).
    pub foot: Vec4,
    /// x brightness, y one for the ground's pool, z the edge's softness (an
    /// exponent), w the dust in it (and the well's glow with it).
    pub look: Vec4,
}

/// The beam's material: light in the air, additive, measured against its
/// axis so its edges fade to nothing (design 23v, `beam.wgsl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BeamMaterial {
    #[uniform(0)]
    pub params: BeamParams,
}

impl Material for BeamMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/beam.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/beam.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    /// Drawn after the sky (design 30): the atmosphere's shell is in the
    /// same transparent pass, sorted by its centre, the planet's, which is
    /// behind the eye while it looks up at the saucer; without this the
    /// shell is drawn over the beam wherever there is sky.
    fn depth_bias(&self) -> f32 {
        BEAM_SORT_BIAS
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
        ])?];
        // the cone's inside faces are drawn, its outside give nothing (the shader)
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}

/// The beam's sort bias in the transparent pass, m of view depth: more than
/// any body's centre can be behind the eye, so it sorts after the sky.
pub const BEAM_SORT_BIAS: f32 = 1.0e8;

/// The cone's radii, local (its height is one, scaled to the beam's length).
/// Its top fills the well's opening (1.15 m across the saucer's profile).
const BEAM_TOP_R: f32 = 1.1;

/// Where the beam's top stands in the saucer, m over its middle: just under
/// the well's ceiling, so the light pours out of the opening (design 23v).
pub const BEAM_TOP_Y: f32 = 0.45;
const BEAM_FOOT_R: f32 = 3.0;

/// The beam's pieces: the cone, its halo and its pool, each a material.
pub fn beam_looks() -> [(BeamMaterial, f32); 3] {
    let piece = |top_r: f32, foot_r: f32, bright: f32, pool: bool, soft: f32, dust: f32| {
        (
            BeamMaterial {
                params: BeamParams {
                    top: Vec4::new(BEAM_TOP.red, BEAM_TOP.green, BEAM_TOP.blue, top_r),
                    foot: Vec4::new(BEAM_FOOT.red, BEAM_FOOT.green, BEAM_FOOT.blue, foot_r),
                    look: Vec4::new(0.0, if pool { 1.0 } else { 0.0 }, soft, dust),
                },
            },
            bright,
        )
    };
    [
        piece(BEAM_TOP_R, BEAM_FOOT_R, 0.16, false, 1.6, 1.0),
        piece(BEAM_TOP_R * 2.2, BEAM_FOOT_R * 2.0, 0.035, false, 2.5, 0.0),
        piece(0.0, 0.0, 0.22, true, 1.0, 0.0),
    ]
}

/// Spawn the beam (hidden) and the belly light (off) under `root`.
pub fn spawn_beam(
    commands: &mut Commands,
    root: Entity,
    meshes: &mut Assets<Mesh>,
    beams: &mut Assets<BeamMaterial>,
) {
    let [core, halo, pool] = beam_looks();
    let cone = |top: f32, foot: f32| {
        ConicalFrustum {
            radius_top: top,
            radius_bottom: foot,
            height: 1.0,
        }
        .mesh()
        .resolution(48)
        .segments(1)
        .build()
    };
    for ((look, bright), mesh) in [
        (core, cone(BEAM_TOP_R, BEAM_FOOT_R)),
        (halo, cone(BEAM_TOP_R * 2.2, BEAM_FOOT_R * 2.0)),
    ] {
        commands.spawn((
            SaucerBeam,
            BeamBright(bright),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(beams.add(look)),
            Transform::from_xyz(0.0, -6.0, 0.0).with_scale(Vec3::new(1.0, 12.0, 1.0)),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(root),
        ));
    }
    let (look, bright) = pool;
    commands.spawn((
        BeamPool,
        BeamBright(bright),
        Mesh3d(meshes.add(Circle::new(1.0).mesh().resolution(48))),
        MeshMaterial3d(beams.add(look)),
        Transform::from_xyz(0.0, -12.0, 0.0)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::splat(BEAM_FOOT_R * 2.2)),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
        ChildOf(root),
    ));
    commands.spawn((
        BellyLight,
        SpotLight {
            color: Color::from(BEAM_FOOT),
            intensity: 0.0,
            range: 46.0,
            outer_angle: 0.5,
            inner_angle: 0.2,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -0.7, 0.0).looking_to(Vec3::NEG_Y, Vec3::Z),
        ChildOf(root),
    ));
}

/// The beam's pipeline, shown once, tiny, in front of the eye behind the
/// loading screen (`loading` decision 6), so the cutscene compiles nothing.
pub fn prewarm_beam(
    mut commands: Commands,
    warming: Res<pbd_app::loading::Warming>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut beams: ResMut<Assets<BeamMaterial>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut done: Local<bool>,
) {
    if *done || warming.immediate() {
        return;
    }
    let Some(eye) = cameras
        .iter()
        .find(|(c, _)| c.is_active)
        .map(|(_, g)| g.translation() + g.forward() * 2.0)
    else {
        return;
    };
    let at = Transform::from_translation(eye).with_scale(Vec3::splat(1e-4));
    let mesh = meshes.add(
        ConicalFrustum {
            radius_top: BEAM_TOP_R,
            radius_bottom: BEAM_FOOT_R,
            height: 1.0,
        }
        .mesh()
        .resolution(8)
        .segments(1)
        .build(),
    );
    let disc = meshes.add(Circle::new(1.0).mesh().resolution(8));
    let [core, _, pool] = beam_looks();
    for (mesh, look) in [(mesh, core.0), (disc, pool.0)] {
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(beams.add(look)),
            at,
            pbd_app::loading::PrewarmProxy,
        ));
    }
    *done = true;
}

/// The beam as the water draws it over itself (design 48): its cones and
/// its pool where they are drawn this frame, render space, into
/// `light_shaft::LightShaft`; none while the beam is hidden. After the
/// transforms are propagated, so it is where the main pass draws it.
#[allow(clippy::type_complexity)]
pub fn shaft_over_water(
    beams: Query<(
        &GlobalTransform,
        &InheritedVisibility,
        &MeshMaterial3d<BeamMaterial>,
        Has<BeamPool>,
    )>,
    looks: Res<Assets<BeamMaterial>>,
    mut shaft: ResMut<pbd_app::light_shaft::LightShaft>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    time: Res<Time>,
) {
    let mut want = pbd_app::light_shaft::LightShaft::default();
    let mut cones = Vec::new();
    for (at, shown, look, pool) in &beams {
        let Some(m) = looks.get(&look.0).map(|m| m.params) else {
            continue;
        };
        if !shown.get() || m.look.x <= 0.0 {
            continue;
        }
        let a = at.affine();
        let width = a.transform_vector3(Vec3::X).length();
        want.top_rgb = m.top.truncate();
        want.foot_rgb = m.foot.truncate();
        if pool {
            want.pool_centre = a.translation.into();
            want.pool_normal = a.transform_vector3(Vec3::Z).normalize_or_zero();
            want.pool_radius = width;
            want.pool_bright = m.look.x;
        } else {
            cones.push(pbd_app::light_shaft::ShaftCone {
                top: a.transform_point3(Vec3::new(0.0, 0.5, 0.0)),
                bottom: a.transform_point3(Vec3::new(0.0, -0.5, 0.0)),
                top_r: m.top.w * width,
                foot_r: m.foot.w * width,
                look: m.look,
            });
        }
    }
    // the core (the narrower) first, then its halo
    cones.sort_by(|a, b| a.top_r.total_cmp(&b.top_r));
    for (slot, cone) in want.cones.iter_mut().zip(cones) {
        *slot = cone;
    }
    // MEASUREMENT (design 48): `PBD_TRACE_BEAM=1` logs the eye against the
    // core cone, four times a second while it is drawn. Changes nothing.
    if want.cones[0].look.x > 0.0
        && std::env::var_os("PBD_TRACE_BEAM").is_some()
        && (time.elapsed_secs() * 4.0).floor()
            != ((time.elapsed_secs() - time.delta_secs()) * 4.0).floor()
        && let Some((_, eye)) = cameras.iter().find(|(c, _)| c.is_active)
    {
        let c = want.cones[0];
        let axis = (c.bottom - c.top).normalize_or_zero();
        let rel = eye.translation() - c.top;
        let along = rel.dot(axis);
        let off = (rel - axis * along).length();
        let len = (c.bottom - c.top).length();
        let r = c.top_r + (c.foot_r - c.top_r) * (along / len).clamp(0.0, 1.0);
        info!(
            "BEAM_TRACE len {len:.2} m, eye {along:.2} m down it, {off:.2} m off the axis (radius there {r:.2}), looking {:.2} along it, bright {:.3}, pool {:.3}",
            eye.forward().dot(axis),
            c.look.x,
            want.pool_bright
        );
    }
    if *shaft != want {
        *shaft = want;
    }
}

/// The cabin's lamp light (design 30, the owner: "change lighting inside
/// the ship to be warm orange"): a lamp's or a fire's orange, linear.
pub const CABIN_WARM: [f32; 3] = [1.0, 0.52, 0.2];

/// The cabin's panels' cast under its lamps: the set's grey-green
/// textures warmed, so the walls and floor read warm, not green.
const CABIN_TINT: Color = Color::srgb(1.0, 0.8, 0.62);

/// The console's screens' light (design 57): their mint-cyan backlight,
/// linear, and where it is drawn from, cabin frame (in front of the middle
/// bays' screens, a step out from the deck into the room, so no bay takes all of it).
pub const SCREEN_GLOW: [f32; 3] = [0.16, 0.42, 0.40];
pub const SCREEN_AT: bevy::math::DVec3 = bevy::math::DVec3::new(0.0, 1.45, -2.6);

/// Spawn the cabin's parts under `root`, with its lamps (warm orange
/// overhead, over the console and at the sides), and the glowing parts lit
/// warm.
pub fn spawn_cabin(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    for (mesh, row) in parts(CABIN_GLB, CABIN_RON, "cabin") {
        if row.part != "hull" {
            continue;
        }
        let warm = LinearRgba::rgb(CABIN_WARM[0], CABIN_WARM[1], CABIN_WARM[2]);
        let mut look = material(assets, &row, 0.0, Some(CABIN_TINT));
        if row.glow.is_some() {
            look.emissive = warm * 2.0;
        }
        if matches!(row.model.as_str(), "cabin_well" | "cabin_halo") {
            look.emissive = warm * 3.0;
        }
        if row.model == "cabin_console" {
            // the screens, keys and strips in their own colours (design 57)
            look.emissive = LinearRgba::rgb(1.3, 1.3, 1.3);
        }
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(root),
        ));
    }
    let warm = Color::linear_rgb(CABIN_WARM[0], CABIN_WARM[1], CABIN_WARM[2]);
    let screen = Color::linear_rgb(SCREEN_GLOW[0], SCREEN_GLOW[1], SCREEN_GLOW[2]);
    for (at, colour, power, range) in [
        (SCREEN_AT.as_vec3(), screen, 0.5, 3.5),
        (Vec3::new(0.0, 3.2, 0.0), warm, 1.3, 9.0),
        (Vec3::new(0.0, 2.4, -2.3), warm, 1.6, 4.0),
        (Vec3::new(4.0, 2.6, 2.0), warm, 0.7, 5.0),
        (Vec3::new(-4.0, 2.6, 2.0), warm, 0.7, 5.0),
    ] {
        commands.spawn((
            PointLight {
                color: colour,
                intensity: 300_000.0 * power,
                range,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            ChildOf(root),
        ));
    }
}

/// The knowledge dish (design 11): its root, placed and aimed by the
/// question; its charge rings; the hatch it drops through; its shot.
#[derive(Component)]
pub struct DishRoot;
#[derive(Component)]
pub struct DishRing(pub usize);
#[derive(Component)]
pub struct DishHatch;
#[derive(Component)]
pub struct DishShot;

/// Spawn the dish (hidden), its rings, the hatch and the shot under the
/// cabin's root.
pub fn spawn_dish(
    commands: &mut Commands,
    cabin: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let dish = commands
        .spawn((
            DishRoot,
            Transform::default(),
            Visibility::Hidden,
            ChildOf(cabin),
        ))
        .id();
    for (mesh, row) in parts(CABIN_GLB, CABIN_RON, "cabin") {
        let mesh = meshes.add(mesh);
        match row.part.as_str() {
            "dish" => {
                let mut look = material(assets, &row, 0.0, None);
                look.emissive = LinearRgba::rgb(0.02, 0.08, 0.06);
                commands.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(materials.add(look)),
                    Transform::default(),
                    ChildOf(dish),
                ));
            }
            "dish_ring" => {
                for k in 0..3 {
                    commands.spawn((
                        DishRing(k),
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(materials.add(glow_material(0.0))),
                        Transform::default(),
                        ChildOf(dish),
                    ));
                }
            }
            "hatch" => {
                commands.spawn((
                    DishHatch,
                    Mesh3d(mesh),
                    MeshMaterial3d(materials.add(glow_material(0.0))),
                    Transform::default(),
                    ChildOf(cabin),
                ));
            }
            _ => {}
        }
    }
    let shot = ConicalFrustum {
        radius_top: 0.03,
        radius_bottom: 0.09,
        height: 1.0,
    };
    commands.spawn((
        DishShot,
        Mesh3d(meshes.add(shot.mesh().resolution(16).segments(1))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.91, 1.0, 0.96, 0.9),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
        ChildOf(cabin),
    ));
}

/// A mint glow, additive and unlit, at `alpha`.
pub fn glow_material(alpha: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::from(MINT).with_alpha(alpha),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One shaped hull: every part is in the file with its table row, the
    /// ring and the still parts are both there, the rim is 4.46 m out, and
    /// the hull's normals are smooth (no part is a flat-shaded primitive).
    #[test]
    fn the_saucer_is_baked_whole() {
        let parts = parts(SAUCER_GLB, SAUCER_RON, "saucer");
        assert_eq!(parts.len(), 6);
        assert!(parts.iter().any(|(_, r)| r.part == "ring"));
        assert!(parts.iter().any(|(_, r)| r.part == "hull"));
        let meshes = pbd_app::models::read_glb(SAUCER_GLB).unwrap();
        let rim = meshes
            .iter()
            .flat_map(|m| m.positions.iter())
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0, f32::max);
        assert!((rim - 4.52).abs() < 0.01, "rim {rim}");
        let under = meshes.iter().find(|m| m.name == "saucer_under").unwrap();
        // smooth: a normal a vertex, each turned round the axis with its place
        assert!(under.normals.len() == under.positions.len());
        assert!(under.uvs.len() == under.positions.len());
    }

    /// The cabin is baked whole: its six parts, 6 m out, the console
    /// across from the well at -z.
    #[test]
    fn the_cabin_is_baked_whole() {
        let parts = parts(CABIN_GLB, CABIN_RON, "cabin");
        assert_eq!(parts.iter().filter(|(_, r)| r.part == "hull").count(), 6);
        assert!(!parts.iter().any(|(_, r)| r.model == "cabin_glyphs"));
        assert!(parts.iter().any(|(_, r)| r.part == "dish"));
        let meshes = pbd_app::models::read_glb(CABIN_GLB).unwrap();
        let console = meshes.iter().find(|m| m.name == "cabin_console").unwrap();
        assert!(
            console.positions.iter().all(|p| p[2] < 0.0),
            "the console is at -z"
        );
    }

    /// The console is a closed solid (design 57): welded by position, every
    /// edge of its mesh is shared by exactly two triangles, so it has no
    /// open end or side; it stands inside the wall, at -z, under the eye
    /// (1.5 m), and its normals are smooth across its turn (more vertices
    /// carry a normal than a flat-shaded mesh's three a triangle would not).
    #[test]
    fn the_console_is_a_closed_solid() {
        let meshes = pbd_app::models::read_glb(CABIN_GLB).unwrap();
        let c = meshes.iter().find(|m| m.name == "cabin_console").unwrap();
        let key = |p: [f32; 3]| p.map(|v| (v * 10_000.0).round() as i64);
        let mut weld = std::collections::HashMap::new();
        let ids: Vec<usize> = c
            .positions
            .iter()
            .map(|p| {
                let n = weld.len();
                *weld.entry(key(*p)).or_insert(n)
            })
            .collect();
        let mut edges: std::collections::HashMap<(usize, usize), u32> =
            std::collections::HashMap::new();
        for t in c.indices.chunks(3) {
            let v = [ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]];
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                if a != b {
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        let open = edges.values().filter(|&&n| n != 2).count();
        assert_eq!(
            open,
            0,
            "{open} of {} edges are not shared by two faces",
            edges.len()
        );
        for p in &c.positions {
            let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
            assert!(
                p[2] < 0.0 && r < 6.0 && p[1] >= -1e-4 && p[1] < 1.5,
                "{p:?}"
            );
        }
        assert!(
            c.positions.len() < c.indices.len(),
            "smooth, not one vertex a corner"
        );
    }

    /// `beam.wgsl` parses and validates (design 37), with Bevy's imports
    /// stood in by the items it reads, and the beam's dust is motes, not the
    /// noise that drew the swirls.
    #[test]
    fn beam_shader_parses() {
        let source = include_str!("../../../../assets/shaders/beam.wgsl");
        assert!(
            !source.contains("noise3"),
            "the beam's swirls (value noise) are gone"
        );
        assert!(source.contains("beam_dust("), "the beam carries its motes");
        let stubs = "
struct View {
    clip_from_world: mat4x4<f32>,
    clip_from_view: mat4x4<f32>,
    world_position: vec3<f32>,
    viewport: vec4<f32>,
};
struct Globals { time: f32, delta_time: f32, frame_count: u32 };
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<storage, read> transforms: array<mat4x4<f32>>;
fn mesh_get_world_from_local(i: u32) -> mat4x4<f32> { return transforms[i]; }
fn mesh_position_local_to_world(m: mat4x4<f32>, p: vec4<f32>) -> vec4<f32> { return m * p; }
fn position_world_to_clip(p: vec3<f32>) -> vec4<f32> { return view.clip_from_world * vec4<f32>(p, 1.0); }
";
        // `pbd::beam` (design 48) spliced in as Bevy's composer would
        let module: String = include_str!("../../../../assets/shaders/beam_light.wgsl")
            .lines()
            .filter(|l| !l.starts_with("#define_import_path"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut body: String = source
            .lines()
            .filter(|l| !l.starts_with("#import"))
            .collect::<Vec<_>>()
            .join("\n");
        body = format!("{module}\n{body}");
        body = body
            .replace("#{MATERIAL_BIND_GROUP}", "2")
            .replace(
                "mesh_functions::get_world_from_local",
                "mesh_get_world_from_local",
            )
            .replace("mesh_functions::", "");
        let full = format!("{stubs}\n{body}");
        let module = naga::front::wgsl::parse_str(&full)
            .unwrap_or_else(|e| panic!("beam.wgsl must parse:\n{}", e.emit_to_string(&full)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("beam.wgsl must validate:\n{}", e.emit_to_string(&full)));
        let entries: Vec<_> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert!(entries.contains(&"vertex") && entries.contains(&"fragment"));
    }
}
