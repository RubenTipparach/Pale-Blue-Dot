use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use pbd_core::system::{HOME, System};

/// The home system, Aubade (`intro-cutscene` design 23a): the catalog every
/// body in the sky is drawn from.
#[derive(Resource)]
pub struct Aubade(pub System);

/// One body of Aubade drawn in the sky (`intro-cutscene` design 23c): a sphere
/// in its M1 map, placed every frame by [`move_bodies`]. The index is into the
/// catalog's bodies.
#[derive(Component)]
pub struct SystemBody(pub usize);

/// The star field, which is fixed in the system frame and turns with the sky.
#[derive(Component)]
pub struct Stars;

/// The stars' material (`steady-stars`): quads sized in screen pixels by
/// `stars.wgsl`, so a star never falls between pixels and flickers.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct StarMaterial {}

impl Material for StarMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/stars.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/stars.wgsl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// A star `metres` in half-width at the star sphere, as the field was laid
/// out: the half-width of its quad in screen pixels and its intensity. One
/// pixel is 110 m there (1,800 px over a 60 degree field of view, 180 km out).
/// It is drawn as a Gaussian at least 0.8 px wide (the quad three widths
/// out), which sums to the same light at any offset between pixel centres;
/// the light its true footprint held is spread over the Gaussian, so a faint
/// star stays faint.
fn star_pixels(metres: f32) -> (f32, f32) {
    const METRES_PER_PIXEL: f32 = 110.0;
    let sigma = (0.66 * metres / METRES_PER_PIXEL).max(0.8);
    let footprint = (2.0 * metres / METRES_PER_PIXEL).powi(2);
    let area = std::f32::consts::TAU * sigma * sigma;
    (3.0 * sigma, (footprint / area).min(1.0))
}

#[allow(clippy::too_many_arguments)]
pub fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    aubade: Res<Aubade>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut star_materials: ResMut<Assets<StarMaterial>>,
    frame: Res<pbd_app::planet::PlanetRenderFrame>,
    sun: Res<pbd_app::sky::Sun>,
    mut albedos: ResMut<super::body_albedo::BodyAlbedos>,
    mut far_materials: ResMut<Assets<super::body_albedo::FarBodyMaterial>>,
) {
    // The planet's centre in render space (`movement-smoothness` design 6).
    let offset = frame.center.as_vec3();
    let sun = sun.direction();
    commands.spawn((
        Name::new("Sun"),
        SunLight,
        DirectionalLight {
            illuminance: 15_000.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_translation(sun * 10_000.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Every body of Aubade but Tenebris itself, a basic sphere in its map (design 23c); Lantern is
    // the moon the sky had. Drawn whatever the camera's frustum: they are hundreds of km out.
    let system = &aubade.0;
    for (index, body) in system.bodies.iter().enumerate() {
        if body.id == HOME {
            continue;
        }
        let radius = body.radius_m as f32;
        let (rings, segments) = if body.giant {
            (body.rings, 96)
        } else {
            (false, 48)
        };
        // A body with ground of its own in a map baked from it (design 31);
        // the rest in their placeholder maps.
        let map = body.generator.is_none().then(|| {
            assets.load_with_settings(
                format!("textures/bodies/map_{}.png", body.map),
                |s: &mut ImageLoaderSettings| {
                    s.sampler = ImageSampler::nearest();
                },
            )
        });
        let standard = StandardMaterial {
            base_color_texture: map,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        };
        let mut entity = commands.spawn((
            Name::new(body.name.clone()),
            SystemBody(index),
            Mesh3d(meshes.add(Sphere::new(radius).mesh().uv(segments, segments / 2))),
            Transform::from_translation(Vec3::new(0.0, -1.0e6, 0.0)),
            bevy::camera::visibility::NoFrustumCulling,
        ));
        match body.generator {
            // lit as the terrain is (`far_body.wgsl`)
            Some(generator) => {
                let material = far_materials.add(super::body_albedo::far_body(&standard));
                albedos.wear(generator, material.id());
                entity.insert(MeshMaterial3d(material));
            }
            None => {
                entity.insert(MeshMaterial3d(materials.add(standard)));
            }
        }
        if rings {
            // Amber's rings, 1.35 to 2.3 radii, in its equator
            entity.with_child((
                Mesh3d(
                    meshes.add(
                        Annulus::new(radius * 1.35, radius * 2.3)
                            .mesh()
                            .resolution(96),
                    ),
                ),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgba(0.85, 0.78, 0.63, 0.55),
                    alpha_mode: AlphaMode::Blend,
                    double_sided: true,
                    cull_mode: None,
                    perceptual_roughness: 1.0,
                    ..default()
                })),
                Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                bevy::camera::visibility::NoFrustumCulling,
            ));
        }
    }
    let mut positions = Vec::new();
    let mut corners = Vec::new();
    let mut colors = Vec::new();
    for i in 0..1400_u32 {
        let hash = |v: u32| {
            let mut x = v.wrapping_mul(747796405).wrapping_add(2891336453);
            x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
            ((x >> 22) ^ x) as f32 / u32::MAX as f32
        };
        let y = hash(i * 3 + 7) * 2.0 - 1.0;
        let angle = hash(i * 3 + 9) * std::f32::consts::TAU;
        let direction = Vec3::new(
            (1.0 - y * y).sqrt() * angle.cos(),
            y,
            (1.0 - y * y).sqrt() * angle.sin(),
        );
        let size = 20.0 + hash(i * 3 + 11).powi(8) * 150.0;
        let center = direction * 180_000.0;
        let (half, intensity) = star_pixels(size);
        let tint = if i % 5 == 0 {
            [0.56, 0.72, 1.0]
        } else {
            [0.9, 0.88, 0.75]
        };
        let tint = [
            tint[0] * intensity,
            tint[1] * intensity,
            tint[2] * intensity,
            1.0,
        ];
        for (x, y) in [
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ] {
            positions.push(center.to_array());
            corners.push([x * half, y * half]);
            colors.push(tint);
        }
    }
    let star_mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    commands.spawn((
        Mesh3d(meshes.add(star_mesh)),
        MeshMaterial3d(star_materials.add(StarMaterial::default())),
        bevy::camera::visibility::NoFrustumCulling,
        Transform::from_translation(offset),
        Stars,
    ));
}

/// Every body of Aubade where the catalog puts it at the clock's time, in the
/// system frame, carried into the planet's by the spin: they cross the sky as
/// the planet turns under them, as the sun does. The same clock as the sun's,
/// so the star the catalog places and the sun the light comes from agree.
#[allow(clippy::type_complexity)]
pub fn move_bodies(
    aubade: Res<Aubade>,
    frame: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    sun: Res<pbd_app::sky::Sun>,
    mut bodies: Query<(
        &SystemBody,
        &mut Transform,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&MeshMaterial3d<super::body_albedo::FarBodyMaterial>>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut far_materials: ResMut<Assets<super::body_albedo::FarBodyMaterial>>,
) {
    let turn = sun.sky_rotation().as_dquat();
    let placed = aubade.0.placed(sun.clock);
    let star = System::star_from_home(sun.clock);
    for (body, mut transform, material, far) in &mut bodies {
        let Some(at) = placed.iter().find(|p| p.index == body.0) else {
            continue;
        };
        // Render space: physics less the render origin, in f64.
        transform.translation = (turn * at.position_m - frame.0.origin - render.origin).as_vec3();
        // In Tenebris's shadow, a body is dark (design 23l): the sun's light
        // on it is the share of the star's disc the planet leaves it.
        let lit = pbd_core::system::sunlight_past(
            at.position_m,
            bevy::math::DVec3::ZERO,
            f64::from(pbd_app::planet::planet_radius()),
            star,
        ) as f32;
        if let Some(material) = material {
            shade(&mut materials, &material.0, lit);
        }
        if let Some(far) = far {
            shade_far(&mut far_materials, &far.0, lit);
        }
    }
}

/// [`shade`] for a world drawn in its baked map (design 31): the share of
/// the star it sees, in its own look, its floor the terrain's.
pub fn shade_far(
    materials: &mut Assets<super::body_albedo::FarBodyMaterial>,
    handle: &Handle<super::body_albedo::FarBodyMaterial>,
    lit: f32,
) {
    let k = lit.clamp(0.0, 1.0);
    if materials
        .get(handle)
        .is_some_and(|m| (m.extension.look.y - k).abs() > 0.004)
        && let Some(m) = materials.get_mut(handle)
    {
        m.extension.look.y = k;
    }
}

/// Scale a material of its own by `lit` (0..1) of the sun's light, kept
/// over a starlit floor, changing it only when it moves: its glow is left
/// as it is.
pub fn shade(
    materials: &mut Assets<StandardMaterial>,
    handle: &Handle<StandardMaterial>,
    lit: f32,
) {
    let k = lit.clamp(0.0, 1.0).max(SHADED_FLOOR);
    let Some(m) = materials.get(handle) else {
        return;
    };
    let now = m.base_color.to_linear().red;
    if (now - k).abs() > 0.004
        && let Some(m) = materials.get_mut(handle)
    {
        m.base_color = Color::linear_rgb(k, k, k);
    }
}

/// What a body or the saucer keeps in full shadow: the starlight's share.
pub const SHADED_FLOOR: f32 = 0.04;

/// How far the star field's centre may stand from the eye, m. Within it the
/// field stays centred on the planet as it always was, so nothing changes
/// from the ground or in flight; past it (the intro cutscene's voyage, far
/// out) the centre is held this far from the eye toward the planet, so the
/// eye never leaves the 180 km sphere the stars are laid on.
const STARS_HELD_M: f64 = 8_000.0;

/// The active camera, for the star field.
type Eyes<'w, 's> =
    Query<'w, 's, (&'static Camera, &'static Transform), (With<Camera3d>, Without<Stars>)>;

/// Keep the star field round the eye: centred on the planet while the eye is
/// near it, and following the eye out past [`STARS_HELD_M`]. After the render
/// origin's rebase and every camera writer, cast from f64.
pub fn center_stars(
    frame: Res<pbd_app::planet::PlanetRenderFrame>,
    cameras: Eyes,
    mut stars: Query<&mut Transform, (With<Stars>, Without<Camera3d>)>,
) {
    let Some(eye) = cameras
        .iter()
        .find(|(camera, _)| camera.is_active)
        .map(|(_, t)| t.translation.as_dvec3())
    else {
        return;
    };
    let to_centre = frame.center - eye;
    let length = to_centre.length();
    let held = if length > STARS_HELD_M {
        to_centre * (STARS_HELD_M / length)
    } else {
        to_centre
    };
    for mut transform in &mut stars {
        transform.translation = (eye + held).as_vec3();
    }
}

/// The star field turns with the sky. One rotation, the sun's own, so a night
/// in which the sun set and the stars stood still cannot be drawn.
pub fn turn_stars(sun: Res<pbd_app::sky::Sun>, mut stars: Query<&mut Transform, With<Stars>>) {
    for mut transform in &mut stars {
        transform.rotation = sun.sky_rotation();
    }
}

/// The scene's key light. Marked so it can be aimed at the sun every frame
/// rather than at the constant it was spawned with.
#[derive(Component)]
pub struct SunLight;

/// Keep the key light on the sun.
///
/// A directional light spawned once at a fixed direction is a world where the
/// sun's own shell sets and the light on the ground does not, which is worse
/// than no cycle at all: the terminator would cross a landscape that stayed
/// lit from the morning.
pub fn follow_sun(sun: Res<pbd_app::sky::Sun>, mut lights: Query<&mut Transform, With<SunLight>>) {
    let direction = sun.direction();
    for mut transform in &mut lights {
        *transform =
            Transform::from_translation(direction * 10_000.0).looking_at(Vec3::ZERO, Vec3::Y);
    }
}
