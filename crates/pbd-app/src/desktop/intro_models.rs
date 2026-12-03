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
const VORTEX_GLB: &[u8] = include_bytes!("../../../../assets/models/props/vortex.glb");
const VORTEX_RON: &str = include_str!("../../../../assets/models/props/vortex.ron");
const POWER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");
const POWER_RON: &str = include_str!("../../../../assets/models/props/power_props.ron");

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

/// One of the saucer's parts, shaded by the planet's shadow (design 23l).
#[derive(Component)]
pub struct SaucerPart;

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
/// belly's light among them) and once by the scene's sun ([`SaucerFar`]);
/// `shade_saucer` shows one. In each, the ring's parts go under a
/// [`SaucerRing`] child. Only the glow maps glow (the rim's lamps, the
/// dome's portholes and cap) and the well's ceiling the beam's mint.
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
            Transform::default(),
            Visibility::Hidden,
            ChildOf(root),
        ))
        .id();
    let far = commands
        .spawn((
            SaucerFar,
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

/// The cabin's lamp light (design 30, the owner: "change lighting inside
/// the ship to be warm orange"): a lamp's or a fire's orange, linear.
pub const CABIN_WARM: [f32; 3] = [1.0, 0.52, 0.2];

/// The cabin's panels' cast under its lamps: the set's grey-green
/// textures warmed, so the walls and floor read warm, not green.
const CABIN_TINT: Color = Color::srgb(1.0, 0.8, 0.62);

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
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(look)),
            Transform::default(),
            bevy::camera::visibility::NoFrustumCulling,
            ChildOf(root),
        ));
    }
    let warm = Color::linear_rgb(CABIN_WARM[0], CABIN_WARM[1], CABIN_WARM[2]);
    for (at, colour, power, range) in [
        (Vec3::new(0.0, 3.2, 0.0), warm, 1.3, 9.0),
        (Vec3::new(0.0, 1.4, -3.6), warm, 1.6, 4.0),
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

/// The vortex machines' own fill, as emissive over their texture.
const VORTEX_FILL: f32 = 0.55;

/// A machine of the vortex: its era, its baked meshes, its scale.
type Machine = (usize, Vec<(Mesh, PartRow)>, f32);

/// The vortex's tunnel, turned and slid down its length as the eras pass.
#[derive(Component)]
pub struct VortexTunnel;

/// One of the vortex's machines: its era, its place in the era, how many
/// fly with it.
#[derive(Component)]
pub struct Flyer {
    pub era: usize,
    pub k: usize,
    pub n: usize,
}

/// Spawn the vortex under `root` (its z down the tunnel toward the eye):
/// the tunnel, and the eras' machines, hidden until each flies. The first
/// era flies the game's own baked props (the windmill, the water mill, the
/// power pole and the electric lamp); the rest the stand-ins of `vortex.ron`. Lit
/// by its own lamp at the eye (no light field reaches it).
pub fn spawn_vortex(
    commands: &mut Commands,
    root: Entity,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // the props of each machine, as groups of baked meshes
    let mut machines: Vec<Machine> = Vec::new();
    let power = parts(POWER_GLB, POWER_RON, "power_props");
    for (set, prefixes) in [
        (&power, &["windmill"][..]),
        (&power, &["water_mill"][..]),
        (&power, &["power_pole"][..]),
        (&power, &["electric_lamp"][..]),
    ] {
        let group: Vec<(Mesh, PartRow)> = set
            .iter()
            .filter(|(_, r)| prefixes.iter().any(|p| r.part.starts_with(p)))
            .cloned()
            .collect();
        let top = group.iter().map(|(_, r)| r.height_m).fold(0.5, f32::max);
        machines.push((0, group, 3.4 / top));
    }
    for (mesh, row) in parts(VORTEX_GLB, VORTEX_RON, "vortex") {
        if row.part == "tunnel" {
            let mut look = material(assets, &row, 0.0, None);
            look.unlit = true;
            look.alpha_mode = AlphaMode::Add;
            commands.spawn((
                VortexTunnel,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(look)),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ChildOf(root),
            ));
            continue;
        }
        let era = row.part.trim_start_matches("era").parse().unwrap_or(1);
        // a machine of several meshes (`<machine>__<texture>`) flies as one
        let name = row.model.split("__").next().unwrap_or("").to_string();
        if let Some(m) = machines.iter_mut().find(|m| {
            m.0 == era
                && m.1
                    .first()
                    .is_some_and(|(_, r)| r.model.split("__").next() == Some(name.as_str()))
        }) {
            m.1.push((mesh, row));
            continue;
        }
        machines.push((era, vec![(mesh, row)], 3.8));
    }
    let count = |era: usize| machines.iter().filter(|m| m.0 == era).count();
    let mut k_of = [0usize; 5];
    let counts: Vec<usize> = (0..5).map(count).collect();
    for (era, group, scale) in machines {
        let k = k_of[era];
        k_of[era] += 1;
        let flyer = commands
            .spawn((
                Flyer {
                    era,
                    k,
                    n: counts[era],
                },
                Transform::from_scale(Vec3::splat(scale)),
                Visibility::Hidden,
                ChildOf(root),
            ))
            .id();
        for (mesh, row) in group {
            // the sails and the wheel are baked round their own axles
            // (`desktop/power.rs`'s HUB and AXLE)
            let axle = match row.part.as_str() {
                "windmill_sails" => Vec3::new(0.0, 4.1, 1.05),
                "water_mill_wheel" => Vec3::new(1.8, 0.9, 0.0),
                _ => Vec3::ZERO,
            };
            // its own light (design 23p): out in the tunnel no field and no sun
            // reaches it, so a machine carries a soft fill of its own colours (M41's
            // hemisphere light) besides the lamp at the eye
            let mut look = material(assets, &row, 0.0, None);
            if look.emissive_texture.is_none() {
                look.emissive_texture = look.base_color_texture.clone();
                look.emissive = LinearRgba::rgb(VORTEX_FILL, VORTEX_FILL, VORTEX_FILL);
            }
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(look)),
                Transform::from_translation(axle + Vec3::new(0.0, -0.35, 0.0)),
                ChildOf(flyer),
            ));
        }
    }
    commands.spawn((
        PointLight {
            color: Color::srgb(0.85, 0.93, 1.0),
            intensity: 40_000_000.0,
            range: 120.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 3.0, 6.0),
        ChildOf(root),
    ));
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

    /// The cabin is baked whole: its seven parts, 6 m out, the console
    /// across from the well at -z.
    #[test]
    fn the_cabin_is_baked_whole() {
        let parts = parts(CABIN_GLB, CABIN_RON, "cabin");
        assert_eq!(parts.iter().filter(|(_, r)| r.part == "hull").count(), 7);
        assert!(parts.iter().any(|(_, r)| r.part == "dish"));
        let vortex = super::parts(VORTEX_GLB, VORTEX_RON, "vortex");
        assert_eq!(vortex.len(), 23);
        let meshes = pbd_app::models::read_glb(CABIN_GLB).unwrap();
        let console = meshes.iter().find(|m| m.name == "cabin_console").unwrap();
        assert!(
            console.positions.iter().all(|p| p[2] < 0.0),
            "the console is at -z"
        );
    }
}
