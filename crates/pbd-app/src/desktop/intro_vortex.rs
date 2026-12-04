//! The vortex (`intro-cutscene` design 12, 23n and 33): the tunnel the
//! player falls down after the dish fires, and the knowledge of
//! generations flying through it.
//!
//! - **The tunnel** is the baked tube of `vortex.glb`, drawn three times at
//!   different radii by `assets/shaders/vortex.wgsl` ([`VortexMaterial`]):
//!   tapered streaks of varied length, width and colour on each layer, deep
//!   blue and violet near the eye to gold and white at a pulsing core,
//!   twisting as it pulls in, with wisps and sparks. One uniform a layer is
//!   set a frame; nothing is rebuilt.
//! - **What flies** is the game's own models, or an approved mockup's
//!   baked (design 33), in five eras: the tools (the held tools' hexels,
//!   M17; the survival weapons), the carts (`vehicles::carts::model`), the
//!   small boats (`settlement::pieces::dressing::small_boat`), the mills
//!   and the pole line (`power_props.glb`, `automation_props.glb`), and
//!   M38's car, truck and tank engine (`land_transport.glb`). Each is
//!   fitted to its era's size by its bounds and flies broadside.
//! - **Light.** No field reaches the tunnel (design 23p): each model keeps
//!   a soft fill of its own texture, a cool lamp stands at the eye and a
//!   warm one down at the core, coloured with the tunnel.

use bevy::math::DVec3;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::intro::{IntroCutscene, IntroState, IntroVortex};
use super::intro_models::{PartRow, material, parts};
use super::intro_shots as shots;

const VORTEX_GLB: &[u8] = include_bytes!("../../../../assets/models/props/vortex.glb");
const VORTEX_RON: &str = include_str!("../../../../assets/models/props/vortex.ron");
const POWER_GLB: &[u8] = include_bytes!("../../../../assets/models/props/power_props.glb");
const POWER_RON: &str = include_str!("../../../../assets/models/props/power_props.ron");
const AUTO_GLB: &[u8] = include_bytes!("../../../../assets/models/props/automation_props.glb");
const AUTO_RON: &str = include_str!("../../../../assets/models/props/automation_props.ron");
const LAND_GLB: &[u8] = include_bytes!("../../../../assets/models/props/land_transport.glb");
const LAND_RON: &str = include_str!("../../../../assets/models/props/land_transport.ron");
const TEN_GLB: &[u8] = include_bytes!("../../../../assets/models/props/tenebris_rockets.glb");
const TEN_RON: &str = include_str!("../../../../assets/models/props/tenebris_rockets.ron");
const SHUTTLE_GLB: &[u8] = include_bytes!("../../../../assets/models/props/shuttle.glb");
const SHUTTLE_RON: &str = include_str!("../../../../assets/models/props/shuttle.ron");

/// The tunnel's layers: their radius as a share of the tube's.
const LAYERS: [f32; 3] = [0.55, 0.78, 1.0];

/// Each era's models, fitted to this largest size, m: a tool, a cart on
/// its island, a boat on its island, a mill or a house on its island, a
/// car or an engine, a rocket (design 33).
pub const ERA_SIZE_M: [f32; shots::ERAS] = [2.0, 4.5, 5.5, 7.0, 4.2, 7.0];

/// The models' own soft fill, as emissive over their texture.
const FILL: f32 = 0.3;

/// The tunnel's colours, era by era (design 33): near the eye, midway and
/// at the core, linear. Warm at the start, cooling through cyan to violet.
const PALETTE: [[[f32; 3]; 3]; shots::ERAS] = [
    [[0.10, 0.06, 0.34], [0.95, 0.45, 0.16], [1.0, 0.86, 0.52]],
    [[0.16, 0.05, 0.38], [0.92, 0.32, 0.38], [1.0, 0.80, 0.46]],
    [[0.04, 0.10, 0.40], [0.16, 0.70, 0.95], [1.0, 0.92, 0.70]],
    [[0.06, 0.08, 0.42], [0.20, 0.85, 0.90], [0.92, 0.96, 1.0]],
    [[0.18, 0.05, 0.46], [0.62, 0.36, 1.0], [1.0, 0.90, 1.0]],
    [[0.20, 0.08, 0.42], [1.0, 0.72, 0.34], [1.0, 0.97, 0.86]],
];

/// What `vortex.wgsl` reads (design 33).
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct VortexParams {
    /// rgb near the eye, w the brightness.
    pub edge: Vec4,
    /// rgb midway, w the twist, rad a metre of depth.
    pub mid: Vec4,
    /// rgb the core, w its pulse.
    pub core: Vec4,
    /// x the shot's clock, s; y how far it has fallen, m; z the layer; w
    /// the eye's place down the tube (its local y).
    pub look: Vec4,
}

/// The tunnel's material: light, additive and unlit (`vortex.wgsl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct VortexMaterial {
    #[uniform(0)]
    pub params: VortexParams,
}

impl Material for VortexMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/vortex.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/vortex.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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
        descriptor.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        descriptor.primitive.cull_mode = None;
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = false;
        }
        Ok(())
    }
}

/// One layer of the tunnel, by its number (0 the nearest the axis).
#[derive(Component)]
pub struct VortexLayer(pub usize);

/// The warp's two lights: at the eye (cool) and down at the core (warm).
#[derive(Component)]
pub struct WarpLight {
    pub core: bool,
}

/// One of the vortex's machines: its era, its place in the era, how many
/// fly with it, and its fitted size, m.
#[derive(Component)]
pub struct Flyer {
    pub era: usize,
    pub k: usize,
    pub n: usize,
    pub size: f32,
}

/// The vortex's contents are in.
#[derive(Component)]
pub struct VortexBuilt;

/// One model to fly: its meshes and their materials, and how it is turned
/// so its side faces the eye (its length across the view, its top up).
struct Model {
    era: usize,
    parts: Vec<(Mesh, StandardMaterial)>,
    turn: Quat,
}

/// The fill a textured part carries in the tunnel.
fn filled(mut look: StandardMaterial) -> StandardMaterial {
    if look.emissive_texture.is_none() {
        look.emissive_texture = look.base_color_texture.clone();
        look.emissive = LinearRgba::rgb(FILL, FILL, FILL);
    }
    look
}

/// The terrain atlas (`tilesets/atlas.png`), nearest, lit, with its fill:
/// what the islands' cells wear.
fn atlas_look(assets: &AssetServer) -> StandardMaterial {
    use bevy::image::{ImageLoaderSettings, ImageSampler};
    let atlas = assets.load_with_settings(
        "tilesets/atlas.png",
        |settings: &mut ImageLoaderSettings| settings.sampler = ImageSampler::nearest(),
    );
    // a dimmer fill than the models': the ground's pale stone otherwise reads white
    StandardMaterial {
        emissive_texture: Some(atlas.clone()),
        emissive: LinearRgba::rgb(0.12, 0.12, 0.12),
        base_color_texture: Some(atlas),
        perceptual_roughness: 0.95,
        reflectance: 0.1,
        ..default()
    }
}

/// A textured part in a settlement texture, lit, with its fill.
fn textured(assets: &AssetServer, texture: &str) -> StandardMaterial {
    filled(StandardMaterial {
        base_color_texture: Some(pbd_app::towns::texture(assets, texture)),
        perceptual_roughness: 0.85,
        reflectance: 0.2,
        double_sided: true,
        cull_mode: None,
        ..default()
    })
}

/// The baked parts of `glb` whose part starts with any of `prefixes`, each
/// moved by its axle where it was baked round one.
fn baked(
    assets: &AssetServer,
    glb: &[u8],
    ron: &str,
    what: &str,
    prefixes: &[&str],
) -> Vec<(Mesh, StandardMaterial)> {
    parts(glb, ron, what)
        .into_iter()
        .filter(|(_, r)| prefixes.iter().any(|p| r.part.starts_with(p)))
        .map(|(mut mesh, row): (Mesh, PartRow)| {
            // the sails and the wheels are baked round their own axles
            // (`desktop/power.rs`'s HUB and AXLE, `desktop/automation.rs`'s AXLE)
            let axle = match row.part.as_str() {
                "windmill_sails" => Vec3::new(0.0, 4.1, 1.05),
                "water_mill_wheel" => Vec3::new(1.8, 0.9, 0.0),
                "noria_wheel" => Vec3::new(0.0, 1.9, 0.0),
                _ => Vec3::ZERO,
            };
            if axle != Vec3::ZERO {
                mesh = mesh.translated_by(axle);
            }
            (mesh, filled(material(assets, &row, 0.0, None)))
        })
        .collect()
}

/// The held tools (M17's hexels, their shade baked into their colours as
/// the hand draws them): unlit, so they read whole in the tunnel.
fn held_tool(name: &str) -> Option<(Mesh, StandardMaterial)> {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    let models = pbd_app::held::models();
    let model = models.model(name)?;
    let built = pbd_core::hexel::mesh(&model.hexes, models.spacing);
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    // tool units to metres, as the hand holds it
    let s = model.scale;
    let positions: Vec<[f32; 3]> = built
        .positions
        .iter()
        .map(|p| [p[0] * s, p[1] * s, p[2] * s])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, built.normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, built.colours);
    Some((
        mesh,
        StandardMaterial {
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
    ))
}

/// A weapon (the survival weapons mockup's, `weapon_models`), along +Y.
fn weapon(assets: &AssetServer, good: pbd_core::goods::Good) -> Vec<(Mesh, StandardMaterial)> {
    pbd_app::weapon_models::model(good)
        .map(|(parts, _)| {
            parts
                .iter()
                .map(|p| (p.mesh(), textured(assets, p.texture)))
                .collect()
        })
        .unwrap_or_default()
}

/// A cart as the game draws it (`land-transport` design 10 to 12).
fn cart(
    assets: &AssetServer,
    kind: pbd_core::vehicle::cart::CartKind,
) -> Vec<(Mesh, StandardMaterial)> {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::PrimitiveTopology;
    use pbd_app::vehicles::carts::model;
    let specs = pbd_core::vehicle::cart::CartSpecs::default();
    let mut built = [
        pbd_app::husbandry::rig::Builder::default(),
        pbd_app::husbandry::rig::Builder::default(),
    ];
    model::cart(&mut built, kind, specs.of(kind), model::CartPose::default());
    built
        .into_iter()
        .zip(model::TEXTURES)
        .map(|(b, texture)| {
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            b.write(&mut mesh);
            (mesh, textured(assets, texture))
        })
        .collect()
}

/// A small boat as the game cuts it (the Loon's canoe, the harbours'
/// rowboat), at the size the game gives it.
fn boat(assets: &AssetServer, kind: &str) -> Vec<(Mesh, StandardMaterial)> {
    use pbd_core::settlement::pieces::dressing;
    let repeats = pbd_app::towns::load_repeats();
    let repeat = |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0);
    // the Loon's hull (`vehicles.ron`) and the harbours' rowboat (`Hull::of`)
    let (size, gunwale, floor) = match kind {
        "canoe" => (Vec3::new(5.0, 0.92, 0.36), 0.3, (0.0, 0.0)),
        _ => (Vec3::new(4.2, 1.45, 0.6), 0.45, (0.0, 0.0)),
    };
    let mut cut = dressing::small_boat(&repeat, kind, size, gunwale, floor);
    if kind == "canoe" {
        for (name, buf) in dressing::laid_paddle(&repeat, size, gunwale) {
            cut.entry(name.clone()).or_insert(buf);
        }
    }
    cut.iter()
        .map(|(texture, buf)| (pbd_app::towns::to_mesh(buf), textured(assets, texture)))
        .collect()
}

/// The models of the five eras, in the order they fly (design 33).
fn models(assets: &AssetServer) -> Vec<Model> {
    use pbd_core::goods::Good;
    use pbd_core::vehicle::cart::CartKind;
    let mut out = Vec::new();
    let flat = Quat::IDENTITY;
    // a weapon along +Y laid along x; a craft facing -Z turned to face +x
    let laid = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    let craft = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    // an island tilted toward the eye, so its top and what stands on it read
    let tilt = Quat::from_rotation_x(0.45);
    // era 0: the tools
    for name in ["pickaxe", "axe", "shovel", "rod"] {
        if let Some(part) = held_tool(name) {
            out.push(Model {
                era: 0,
                parts: vec![part],
                turn: flat,
            });
        }
    }
    for good in [Good::BOW, Good::IRON_SWORD] {
        out.push(Model {
            era: 0,
            parts: weapon(assets, good),
            turn: laid,
        });
    }
    // the islands' ground (round 7b): seven cells, and nineteen
    let small = super::intro_islands::Ground::new(1);
    let wide = super::intro_islands::Ground::new(2);
    let atlas = atlas_look(assets);
    let land = |ground: &super::intro_islands::Ground, top, seed| {
        let isl = super::intro_islands::island(ground, top, seed);
        let mut parts = vec![(isl.atlas, atlas.clone())];
        for (texture, mesh) in isl.textured {
            parts.push((mesh, textured(assets, &texture)));
        }
        parts
    };
    let placed = |parts: Vec<(Mesh, StandardMaterial)>, at: Transform| {
        parts
            .into_iter()
            .map(|(m, look)| (m.transformed_by(at), look))
            .collect::<Vec<_>>()
    };
    // era 1: the carts, on a road
    for (k, kind) in [CartKind::HandCart, CartKind::HorseCart]
        .into_iter()
        .enumerate()
    {
        let mut parts = land(&small, super::intro_islands::Top::Road, 11 + k as u32);
        parts.extend(placed(cart(assets, kind), Transform::from_rotation(craft)));
        out.push(Model {
            era: 1,
            parts,
            turn: tilt,
        });
    }
    // era 2: the boats, on a pond
    for (k, kind) in ["canoe", "rowboat"].into_iter().enumerate() {
        let mut parts = land(&wide, super::intro_islands::Top::Pond, 21 + k as u32);
        let at =
            Transform::from_xyz(0.0, super::intro_islands::POND_WATER_Y, 0.0).with_rotation(craft);
        parts.extend(placed(boat(assets, kind), at));
        out.push(Model {
            era: 2,
            parts,
            turn: tilt,
        });
    }
    // era 3: the mills, and two of the building planner's houses
    for (k, (glb, ron, what, prefixes)) in [
        (POWER_GLB, POWER_RON, "power_props", &["windmill"][..]),
        (POWER_GLB, POWER_RON, "power_props", &["water_mill"][..]),
        (AUTO_GLB, AUTO_RON, "automation_props", &["noria"][..]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut parts = land(&small, super::intro_islands::Top::Grass, 31 + k as u32);
        parts.extend(baked(assets, glb, ron, what, prefixes));
        out.push(Model {
            era: 3,
            parts,
            turn: tilt,
        });
    }
    for (k, preset) in ["cottage", "house"].into_iter().enumerate() {
        let mut parts = land(&wide, super::intro_islands::Top::Grass, 41 + k as u32);
        for (texture, mesh) in super::intro_islands::house(&wide, preset, 0) {
            parts.push((mesh, textured(assets, &texture)));
        }
        out.push(Model {
            era: 3,
            parts,
            turn: tilt,
        });
    }
    // era 4: M38's car, truck and tank engine
    for machine in ["early_car", "small_truck", "tank_engine"] {
        out.push(Model {
            era: 4,
            parts: baked(assets, LAND_GLB, LAND_RON, "land_transport", &[machine]),
            turn: flat,
        });
    }
    // era 5: Tenebris's classic rockets and the owner's shuttle, heading into the core
    for rocket in ["classic", "twostage"] {
        out.push(Model {
            era: 5,
            parts: baked(assets, TEN_GLB, TEN_RON, "tenebris_rockets", &[rocket]),
            turn: Quat::from_rotation_z(0.25),
        });
    }
    out.push(Model {
        era: 5,
        parts: baked(assets, SHUTTLE_GLB, SHUTTLE_RON, "shuttle", &["shuttle"]),
        // its side to the eye, the orbiter on the stack's flank
        turn: Quat::from_rotation_z(-0.2) * Quat::from_rotation_y(1.1),
    });
    out.push(Model {
        era: 5,
        parts: baked(assets, TEN_GLB, TEN_RON, "tenebris_rockets", &["tricore"]),
        turn: Quat::from_rotation_z(0.25),
    });
    out.retain(|m| !m.parts.is_empty());
    out
}

/// A mesh's bounds, its own space.
fn bounds(mesh: &Mesh) -> Option<(Vec3, Vec3)> {
    let Some(VertexAttributeValues::Float32x3(ps)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for p in ps {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    (lo.x <= hi.x).then_some((lo, hi))
}

/// Fill the vortex under its root once it is spawned: the tunnel's layers,
/// the eras' models (hidden until each flies) and the warp's lights.
#[allow(clippy::too_many_arguments)]
pub fn build_vortex(
    mut commands: Commands,
    roots: Query<Entity, (With<IntroVortex>, Without<VortexBuilt>)>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tunnels: ResMut<Assets<VortexMaterial>>,
) {
    for root in &roots {
        commands.entity(root).insert(VortexBuilt);
        for (mesh, row) in parts(VORTEX_GLB, VORTEX_RON, "vortex") {
            if row.part != "tunnel" {
                continue;
            }
            let mesh = meshes.add(mesh);
            // the core: a disc of light across the far end (an effect, not a model)
            commands.spawn((
                VortexLayer(3),
                Mesh3d(meshes.add(Circle::new(6.0).mesh().resolution(48))),
                MeshMaterial3d(tunnels.add(VortexMaterial {
                    params: params(0.0, 3, 0),
                })),
                Transform::from_xyz(0.0, 0.0, -50.0),
                bevy::light::NotShadowCaster,
                ChildOf(root),
            ));
            for (layer, radius) in LAYERS.into_iter().enumerate() {
                commands.spawn((
                    VortexLayer(layer),
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(tunnels.add(VortexMaterial {
                        params: params(0.0, layer, 0),
                    })),
                    // the tube's y runs down the tunnel (+z toward the eye)
                    Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::new(radius, 1.0, radius)),
                    bevy::light::NotShadowCaster,
                    ChildOf(root),
                ));
            }
        }
        let all = models(&assets);
        let count = |era: usize| all.iter().filter(|m| m.era == era).count();
        let counts: Vec<usize> = (0..shots::ERAS).map(count).collect();
        let mut k_of = [0usize; shots::ERAS];
        for model in all {
            let era = model.era;
            let k = k_of[era];
            k_of[era] += 1;
            // its bounds as turned, and the scale that fits its era's size
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for (mesh, _) in &model.parts {
                if let Some((a, b)) = bounds(mesh) {
                    for c in [
                        Vec3::new(a.x, a.y, a.z),
                        Vec3::new(b.x, a.y, a.z),
                        Vec3::new(a.x, b.y, a.z),
                        Vec3::new(a.x, a.y, b.z),
                        Vec3::new(b.x, b.y, a.z),
                        Vec3::new(b.x, a.y, b.z),
                        Vec3::new(a.x, b.y, b.z),
                        Vec3::new(b.x, b.y, b.z),
                    ] {
                        let t = model.turn * c;
                        lo = lo.min(t);
                        hi = hi.max(t);
                    }
                }
            }
            let size = ERA_SIZE_M[era];
            let scale = size / (hi - lo).max_element().max(1e-3);
            let centre = (lo + hi) * 0.5;
            let flyer = commands
                .spawn((
                    Flyer {
                        era,
                        k,
                        n: counts[era],
                        size,
                    },
                    Transform::default(),
                    Visibility::Hidden,
                    ChildOf(root),
                ))
                .id();
            let fit = commands
                .spawn((
                    Transform {
                        translation: -centre * scale,
                        rotation: model.turn,
                        scale: Vec3::splat(scale),
                    },
                    Visibility::Inherited,
                    ChildOf(flyer),
                ))
                .id();
            for (mesh, look) in model.parts {
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.add(look)),
                    Transform::default(),
                    bevy::light::NotShadowCaster,
                    ChildOf(fit),
                ));
            }
        }
        // the warp's light: cool at the eye, warm down at the core
        for core in [false, true] {
            commands.spawn((
                WarpLight { core },
                PointLight {
                    color: Color::WHITE,
                    intensity: if core { 40_000_000.0 } else { 6_000_000.0 },
                    range: if core { 90.0 } else { 60.0 },
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(
                    0.0,
                    if core { 0.0 } else { 3.0 },
                    if core { -38.0 } else { 6.0 },
                ),
                ChildOf(root),
            ));
        }
    }
}

/// The era's colours at `through` (0..1) into era `era`, eased into the next.
fn palette(era: usize, through: f64) -> [[f32; 3]; 3] {
    let last = shots::ERAS - 1;
    let (a, b) = (PALETTE[era.min(last)], PALETTE[(era + 1).min(last)]);
    let k = (through * through * (3.0 - 2.0 * through)) as f32;
    let k = (k - 0.6).max(0.0) / 0.4;
    [0, 1, 2].map(|j| [0, 1, 2].map(|i| a[j][i] + (b[j][i] - a[j][i]) * k))
}

/// The tunnel's uniform at `t` s into the vortex for layer `layer`.
fn params(t: f64, layer: usize, era: usize) -> VortexParams {
    let through = (t / shots::ERA_S).fract();
    let c = palette(era, through);
    // the fall speeds up through the shot (M41's pace): 18 m/s rising 60% an era
    let fall = 18.0 * (t + 0.3 * t * t / shots::ERA_S);
    let pulse = 1.0 + 0.3 * (t * std::f64::consts::TAU * 0.9).sin();
    let bright = [1.1, 0.9, 0.75, 1.0][layer.min(3)];
    VortexParams {
        edge: Vec4::new(c[0][0], c[0][1], c[0][2], bright),
        mid: Vec4::new(c[1][0], c[1][1], c[1][2], 0.012 + 0.002 * t as f32),
        core: Vec4::new(c[2][0], c[2][1], c[2][2], pulse as f32),
        look: Vec4::new(t as f32, fall as f32, layer as f32, 10.0),
    }
}

/// The vortex a frame: the tunnel's uniform, the machines flying past and
/// the warp's lights in the tunnel's colours (design 33).
#[allow(clippy::type_complexity)]
pub fn stage_vortex(
    intro: Res<IntroCutscene>,
    layers: Query<(&VortexLayer, &MeshMaterial3d<VortexMaterial>)>,
    mut tunnels: ResMut<Assets<VortexMaterial>>,
    mut flyers: Query<(&Flyer, &mut Transform, &mut Visibility), Without<WarpLight>>,
    mut lights: Query<(&WarpLight, &mut PointLight)>,
) {
    let Some(shots::After::Vortex {
        era, through, t, ..
    }) = intro.after_shot().filter(|_| intro.driving())
    else {
        return;
    };
    for (layer, handle) in &layers {
        if let Some(m) = tunnels.get_mut(&handle.0) {
            m.params = params(t, layer.0, era);
        }
    }
    let c = palette(era, through);
    for (light, mut l) in &mut lights {
        let k = if light.core { c[2] } else { [0.85, 0.92, 1.0] };
        l.color = Color::linear_rgb(k[0], k[1], k[2]);
    }
    // while the cutscene warms, every machine is shown once in front of the
    // eye, so its pipeline is compiled before play (design 33)
    let warming = intro.state == IntroState::Warming;
    for (flyer, mut transform, mut shown) in &mut flyers {
        let at = if warming {
            Some((
                DVec3::new(
                    flyer.k as f64 * 2.0 - 4.0,
                    flyer.era as f64 * 1.5 - 3.0,
                    -12.0,
                ),
                DVec3::ZERO,
            ))
        } else {
            shots::flyer(flyer.era, flyer.k, flyer.n, flyer.size as f64, t)
        };
        if let Some((p, spin)) = at {
            transform.translation = p.as_vec3();
            transform.rotation =
                Quat::from_euler(EulerRot::XYZ, spin.x as f32, spin.y as f32, spin.z as f32);
        }
        let want = if at.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *shown != want {
            *shown = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The vortex's tube is its only baked part, and M38's three machines
    /// are baked whole, each in its own textures, smooth where it is round.
    #[test]
    fn the_vortex_flies_baked_machines() {
        let tube = parts(VORTEX_GLB, VORTEX_RON, "vortex");
        assert_eq!(tube.len(), 1);
        assert_eq!(tube[0].1.part, "tunnel");
        let land = parts(LAND_GLB, LAND_RON, "land_transport");
        for machine in ["early_car", "small_truck", "tank_engine"] {
            let mine: Vec<_> = land.iter().filter(|(_, r)| r.part == machine).collect();
            assert!(mine.len() >= 6, "{machine}: {}", mine.len());
            assert!(mine.iter().all(|(_, r)| r.model.starts_with(machine)));
        }
        let meshes = pbd_app::models::read_glb(LAND_GLB).unwrap();
        for m in &meshes {
            assert_eq!(m.normals.len(), m.positions.len(), "{}", m.name);
            assert_eq!(m.uvs.len(), m.positions.len(), "{}", m.name);
        }
    }

    /// The tunnel's uniform is finite through the whole shot, every layer.
    #[test]
    fn the_tunnels_uniform_is_finite_through_the_shot() {
        let mut t = 0.0;
        while t < shots::VORTEX_S {
            let era = ((t / shots::ERA_S).floor() as usize).min(4);
            for layer in 0..3 {
                let p = params(t, layer, era);
                for v in [p.edge, p.mid, p.core, p.look] {
                    assert!(v.is_finite(), "{t} {layer}");
                }
            }
            t += 0.25;
        }
    }
}
