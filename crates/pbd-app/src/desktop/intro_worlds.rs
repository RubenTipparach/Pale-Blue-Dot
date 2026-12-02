//! The worlds the intro's saucer comes down to (`intro-cutscene` design 9,
//! 10, 14, 17, 23q and 23t), as seen from afar: the far worlds' spheres and
//! Tenebris's in maps made from their generators (`tools/art/world_maps.py`),
//! the catalog's bodies round the camera, each far system's star, the air
//! round a world, the dust that streaks past between the stars, the
//! photographs' flashes, and the pee break's trickle. Near a world the
//! engine's own planet is that world (`intro_planet`).
//!
//! - **Frames.** The route's places are a star system and f64 metres in its
//!   frame (`pbd_core::intro::Place`). While the camera is near home they go
//!   into the planet's frame by the sky's turn and the floating origin, as
//!   the rest of the cutscene does. Past [`PARK_M`] from Tenebris, or in
//!   another system, the game's camera is held still (parked) and everything
//!   is drawn round it from its offset to the camera, worked out in f64 in
//!   the camera's own system's frame before the cast: exact near the camera,
//!   however many light years out.
//! - **Scaled space.** Anything further than [`SCALED_M`] is drawn at that
//!   distance, scaled by the same factor, so it covers the same angle.
//! - **Light.** In a far system the scene's key light is its star's, in its
//!   colour, from where the star stands; out there no light field reaches.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::math::{DQuat, DVec3};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use pbd_core::intro::{Place, Voyage};

/// Past this far from Tenebris the camera is parked and the far things are
/// drawn round it, m (the step 2 voyage went out this far in the planet's
/// frame and drew without trouble).
pub const PARK_M: f64 = 2.0e7;

/// Past this the far things are drawn in scaled space, m (design 23d).
pub const SCALED_M: f64 = 2.0e6;

/// How many dust streaks fly past between the stars (M41's 260).
const DUST: usize = 160;

/// A far world's sphere, by its landing.
#[derive(Component)]
pub struct FarSphere(pub usize);

/// Tenebris's sphere, drawn while the engine's planet is not Tenebris or
/// the camera is parked far out (design 23t).
#[derive(Component)]
pub struct HomeSphere;

/// A star (by its body in `Voyage::bodies`): its ball and its glow.
#[derive(Component)]
pub struct StarBall {
    pub body: usize,
    pub glow: bool,
}

/// The air round a landing's world.
#[derive(Component)]
pub struct AirShell(pub usize);

/// One streak of the dust between the stars.
#[derive(Component)]
pub struct Dust(pub usize);

/// The photographs' flash: its cone and its burst.
#[derive(Component)]
pub struct PhotoFlash {
    pub cone: bool,
}

/// The pee break's trickle (a drop, by its number) and the rings on the
/// water.
#[derive(Component)]
pub struct Trickle(pub usize);
#[derive(Component)]
pub struct Ripple(pub usize);

/// Everything of this module's, gone with the cutscene.
#[derive(Component)]
pub struct WorldsUi;

/// Where the camera is this frame: parked or not, its place on the route,
/// and its render translation. Written by the cutscene's placing.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// Everything drawn round the camera from its offset to it (far out, or
    /// while the engine's planet is not Tenebris).
    pub parked: bool,
    /// The landing whose world the engine's planet is and the camera is at
    /// (design 23t): its sphere, kit and air are the engine's planet's.
    pub visit: Option<usize>,
    pub cam: Place,
    pub cam_render: Vec3,
    /// The camera's turn, render space.
    pub cam_rot: Quat,
    /// System frame to planet frame (the sky's turn at the held clock).
    pub turn: DQuat,
    /// s into the voyage.
    pub v: f64,
    /// The black hold: what flashes only for a moment is drawn now, unseen,
    /// so its pipeline is compiled before play.
    pub warming: bool,
}

/// A place in render space and the scale it is drawn at.
pub fn render_at(
    now: &Now,
    voyage: &Voyage,
    at: Place,
    render_of: impl Fn(DVec3) -> Vec3,
) -> (Vec3, f64) {
    if !now.parked && at.sys == 0 {
        return (render_of(now.turn * at.p), 1.0);
    }
    let rel = voyage.to_sys(at, now.cam.sys) - now.cam.p;
    let d = rel.length();
    let s = if d > SCALED_M { SCALED_M / d } else { 1.0 };
    (now.cam_render + (now.turn * (rel * s)).as_vec3(), s)
}

fn colour((r, g, b): (f32, f32, f32)) -> Color {
    Color::srgb(r, g, b)
}

fn texture(assets: &AssetServer, name: &str) -> Handle<Image> {
    if let Some(map) = name.strip_prefix("bodies:") {
        return assets.load_with_settings(
            format!("textures/bodies/{map}.png"),
            |s: &mut bevy::image::ImageLoaderSettings| {
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: bevy::image::ImageAddressMode::Repeat,
                    address_mode_v: bevy::image::ImageAddressMode::Repeat,
                    ..ImageSamplerDescriptor::nearest()
                });
            },
        );
    }
    pbd_app::towns::texture(assets, name)
}

/// A soft round glow, white at its middle to nothing at its rim: the
/// stars' and the flashes' halo (an effect, not a model).
fn radial(images: &mut Assets<Image>) -> Handle<Image> {
    let n = 64_u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let dx = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let r = (dx * dx + dy * dy).sqrt();
            let a = (1.0 - r).clamp(0.0, 1.0).powf(2.2);
            let v = (a * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, v]);
        }
    }
    images.add(Image::new(
        bevy::render::render_resource::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

/// A cone from its narrow end at the origin to its wide end 1 along +Y,
/// its light fading to nothing at the wide end (design 22: the flash's
/// cone).
fn fading_cone(narrow: f32, wide: f32) -> Mesh {
    let n = 24;
    let mut pos = Vec::new();
    let mut col = Vec::new();
    let mut idx = Vec::new();
    for ring in 0..=8 {
        let v = ring as f32 / 8.0;
        let r = narrow + (wide - narrow) * v;
        let a = (1.0 - v).powf(1.6);
        for k in 0..=n {
            let th = std::f32::consts::TAU * k as f32 / n as f32;
            pos.push([th.cos() * r, v, th.sin() * r]);
            col.push([a, a, a, a]);
        }
    }
    let w = n + 1;
    for ring in 0..8 {
        for k in 0..n {
            let a = (ring * w + k) as u32;
            let b = a + w as u32;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

fn glow(color: Color, texture: Option<Handle<Image>>) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        base_color_texture: texture,
        alpha_mode: AlphaMode::Add,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    }
}

/// Spawn every world's things, hidden until placed.
pub fn spawn(
    commands: &mut Commands,
    voyage: &Voyage,
    assets: &AssetServer,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
) {
    let halo = radial(images);
    let hidden = (Transform::from_xyz(0.0, -1.0e6, 0.0), Visibility::Hidden);
    let far = || bevy::camera::visibility::NoFrustumCulling;
    for (i, landing) in voyage.landings.iter().enumerate() {
        // the pee break's trickle and rings, at Sequoia's river bank
        if i == 0 {
            let drop = meshes.add(Sphere::new(0.035).mesh().ico(1).expect("ico"));
            let water = materials.add(glow(Color::srgba(0.93, 0.90, 0.76, 0.8), None));
            for k in 0..16 {
                commands.spawn((
                    Trickle(k),
                    WorldsUi,
                    Mesh3d(drop.clone()),
                    MeshMaterial3d(water.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
            let ring = meshes.add(Annulus::new(0.85, 1.0).mesh().resolution(28));
            for k in 0..2 {
                commands.spawn((
                    Ripple(k),
                    WorldsUi,
                    Mesh3d(ring.clone()),
                    MeshMaterial3d(materials.add(glow(Color::srgba(0.92, 0.96, 0.93, 0.0), None))),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
        // a far world's sphere, in its generator's map (Sequoia's is the catalog's, drawn by
        // the sky)
        if landing.sys > 0 {
            let map = format!("bodies:map_{}_v1", landing.id);
            let night = landing.night;
            commands.spawn((
                FarSphere(i),
                WorldsUi,
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(96, 48))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color_texture: Some(texture(assets, &map)),
                    emissive: if night {
                        LinearRgba::WHITE
                    } else {
                        LinearRgba::BLACK
                    },
                    emissive_texture:
                        night.then(|| texture(assets, &format!("bodies:map_{}_glow", landing.id))),
                    perceptual_roughness: 1.0,
                    reflectance: 0.0,
                    ..default()
                })),
                hidden,
                far(),
            ));
        }
        // the air: a shell round the world, seen from inside as its sky
        if let Some(air) = landing.air_rgb {
            commands.spawn((
                AirShell(i),
                WorldsUi,
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(64, 32))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: colour(air).with_alpha(0.3),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    cull_mode: Some(bevy::render::render_resource::Face::Front),
                    fog_enabled: false,
                    ..default()
                })),
                bevy::light::NotShadowCaster,
                hidden,
                far(),
            ));
        }
    }
    // Tenebris, as the sky draws a body, in its generator's map
    commands.spawn((
        HomeSphere,
        WorldsUi,
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(96, 48))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(texture(assets, "bodies:map_home")),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })),
        hidden,
        far(),
    ));
    // each star: Aubade's (drawn while the camera is parked, as the sky's sun is not) and the far ones
    let mut stars: Vec<usize> = voyage.landings.iter().map(|l| l.star).collect();
    stars.dedup();
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(48, 24));
    let quad = meshes.add(Rectangle::new(2.0, 2.0));
    for body in stars {
        let l = voyage
            .landings
            .iter()
            .find(|l| l.star == body)
            .expect("a star");
        let c = colour(l.star_rgb);
        commands.spawn((
            StarBall { body, glow: false },
            WorldsUi,
            Mesh3d(ball.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: c,
                emissive: LinearRgba::from(c) * 8.0,
                unlit: true,
                fog_enabled: false,
                ..default()
            })),
            bevy::light::NotShadowCaster,
            hidden,
            far(),
        ));
        commands.spawn((
            StarBall { body, glow: true },
            WorldsUi,
            Mesh3d(quad.clone()),
            MeshMaterial3d(materials.add(glow(c.with_alpha(0.7), Some(halo.clone())))),
            bevy::light::NotShadowCaster,
            hidden,
            far(),
        ));
    }
    // the dust between the stars
    let streak = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let dust = materials.add(glow(Color::srgba(0.75, 0.88, 1.0, 0.0), None));
    for k in 0..DUST {
        commands.spawn((
            Dust(k),
            WorldsUi,
            Mesh3d(streak.clone()),
            MeshMaterial3d(dust.clone()),
            bevy::light::NotShadowCaster,
            hidden,
            far(),
        ));
    }
    // the photographs' flash: a cone thrown toward the planet and a burst at the rim
    commands.spawn((
        PhotoFlash { cone: true },
        WorldsUi,
        Mesh3d(meshes.add(fading_cone(0.2, 7.0))),
        MeshMaterial3d(materials.add(glow(Color::srgba(0.96, 0.98, 1.0, 0.0), None))),
        bevy::light::NotShadowCaster,
        hidden,
        far(),
    ));
    commands.spawn((
        PhotoFlash { cone: false },
        WorldsUi,
        Mesh3d(quad),
        MeshMaterial3d(materials.add(glow(Color::srgba(1.0, 1.0, 1.0, 0.0), Some(halo)))),
        bevy::light::NotShadowCaster,
        hidden,
        far(),
    ));
}

/// A hash in 0..1 for the dust's fixed field.
fn h(i: u32, k: u32) -> f64 {
    let mut x = i
        .wrapping_mul(747_796_405)
        .wrapping_add(k.wrapping_mul(2_891_336_453));
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    f64::from((x >> 22) ^ x) / f64::from(u32::MAX)
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pee break at voyage time `v` (design 17; M41's): how far through the
/// stop (`None` outside it), Quo's height up the beam, and how much the
/// trickle runs.
pub fn pee_at(voyage: &Voyage, v: f64) -> Option<(f64, f64, f64)> {
    let (a, b) = voyage.pee;
    let pu = (v - a) / (b - a);
    if !(-0.02..0.95).contains(&pu) {
        return None;
    }
    let down = ease(pu / 0.16);
    let up = ease((pu - 0.76) / 0.1);
    let h = (1.0 - down + up) * (voyage.pee_over_m - 2.0);
    let go = ((pu - 0.24) / 0.04).clamp(0.0, 1.0) * ((0.7 - pu) / 0.04).clamp(0.0, 1.0);
    Some((pu, h, go))
}

type Q<'w, 's, C, F = ()> = Query<'w, 's, C, F>;

/// Place everything of the worlds for this frame (after the camera's own
/// placing, `intro::settle`), the sky's own sun and bodies hidden while the
/// camera is parked far out, and the key light in a far system.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn place(
    intro: Res<super::intro::IntroCutscene>,
    now: Res<super::intro::IntroNow>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    mut spheres: Q<(&FarSphere, &mut Transform, &mut Visibility), Without<HomeSphere>>,
    mut stars: Q<
        (&StarBall, &mut Transform, &mut Visibility),
        (Without<HomeSphere>, Without<FarSphere>),
    >,
    mut shells: Q<
        (
            &AirShell,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        (Without<HomeSphere>, Without<FarSphere>, Without<StarBall>),
    >,
    mut dust: Q<
        (
            &Dust,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<HomeSphere>,
            Without<FarSphere>,
            Without<StarBall>,
            Without<AirShell>,
        ),
    >,
    mut flashes: Q<
        (
            &PhotoFlash,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<HomeSphere>,
            Without<FarSphere>,
            Without<StarBall>,
            Without<AirShell>,
            Without<Dust>,
        ),
    >,
    mut trickles: Q<
        (&Trickle, &mut Transform, &mut Visibility),
        (
            Without<HomeSphere>,
            Without<FarSphere>,
            Without<StarBall>,
            Without<AirShell>,
            Without<Dust>,
            Without<PhotoFlash>,
        ),
    >,
    mut ripples: Q<
        (
            &Ripple,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        (
            Without<HomeSphere>,
            Without<FarSphere>,
            Without<StarBall>,
            Without<AirShell>,
            Without<Dust>,
            Without<PhotoFlash>,
            Without<Trickle>,
        ),
    >,
    mut sun: Q<
        (&mut Transform, &mut DirectionalLight),
        (
            With<super::scene::SunLight>,
            Without<HomeSphere>,
            Without<FarSphere>,
            Without<StarBall>,
            Without<AirShell>,
            Without<Dust>,
            Without<PhotoFlash>,
            Without<Trickle>,
            Without<Ripple>,
        ),
    >,
    (mut home, mut bodies, mut disc, aubade): (
        Q<(&mut Transform, &mut Visibility), With<HomeSphere>>,
        Q<
            (&super::scene::SystemBody, &mut Transform, &mut Visibility),
            (
                Without<HomeSphere>,
                Without<FarSphere>,
                Without<StarBall>,
                Without<AirShell>,
                Without<Dust>,
                Without<PhotoFlash>,
                Without<Trickle>,
                Without<Ripple>,
                Without<super::scene::SunLight>,
                Without<pbd_app::sky::SunDisc>,
            ),
        >,
        Q<
            &mut Visibility,
            (
                With<pbd_app::sky::SunDisc>,
                Without<HomeSphere>,
                Without<FarSphere>,
                Without<StarBall>,
                Without<AirShell>,
                Without<Dust>,
                Without<PhotoFlash>,
                Without<Trickle>,
                Without<Ripple>,
                Without<super::scene::SystemBody>,
            ),
        >,
        Res<super::scene::Aubade>,
    ),
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let materials = &mut *materials;
    let now = now.0;
    let Some(voyage) = intro.voyage().cloned() else {
        return;
    };
    let voyage = &*voyage;
    let render_of = |p: DVec3| super::intro::render_of(p, &physics, &render);
    // The sky's sun: the engine's own while its planet is the world the camera
    // is at, so the sun seen is the one the ground is lit by (far out it draws
    // its own stars).
    let parked = now.is_some_and(|n| n.parked);
    let disc_on = now.is_none_or(|n| !n.parked || n.visit.is_some());
    for mut v in disc.iter_mut() {
        v.set_if_neq(if disc_on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let set = |v: &mut Visibility, on: bool| {
        let want = if on {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    };
    let Some(now) = now else {
        for (_, mut v) in home.iter_mut() {
            set(&mut v, false);
        }
        for (_, mut t, mut v) in bodies.iter_mut() {
            v.set_if_neq(Visibility::Inherited);
            if t.scale != Vec3::ONE {
                t.scale = Vec3::ONE;
            }
        }
        for (_, _, mut v) in spheres.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v) in stars.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v, _) in shells.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v, _) in dust.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v, _) in flashes.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v) in trickles.iter_mut() {
            set(&mut v, false);
        }
        for (_, _, mut v, _) in ripples.iter_mut() {
            set(&mut v, false);
        }
        return;
    };
    let v = now.v;
    let at = |p: Place| render_at(&now, voyage, p, render_of);
    let ship = voyage.ship_at(v);
    // The catalog's bodies: the sky places them while the engine's planet is
    // Tenebris and the camera near it; otherwise round the camera, as the
    // far worlds are (design 23t). The world visited is the engine's planet.
    let visited = now.visit.map(|k| voyage.landings[k].id.as_str());
    for (body, mut t, mut vis) in bodies.iter_mut() {
        if !parked {
            vis.set_if_neq(Visibility::Inherited);
            if t.scale != Vec3::ONE {
                t.scale = Vec3::ONE;
            }
            continue;
        }
        let id = aubade.0.bodies[body.0].id.as_str();
        let sphere = voyage.bodies.iter().find(|b| b.sys == 0 && b.id == id);
        let on = now.cam.sys == 0 && visited != Some(id) && sphere.is_some();
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(b) = sphere.filter(|_| on) else {
            continue;
        };
        let (p, s) = at(Place {
            sys: 0,
            p: b.center,
        });
        t.translation = p;
        t.scale = Vec3::splat(s as f32);
    }
    // Tenebris itself, while it is not the engine's planet near the camera
    for (mut t, mut vis) in home.iter_mut() {
        let on = parked && now.cam.sys == 0;
        set(&mut vis, on);
        if !on {
            continue;
        }
        let (p, s) = at(Place {
            sys: 0,
            p: DVec3::ZERO,
        });
        t.translation = p;
        // its map is laid as the planet frame's ground (`world_maps.py`): the
        // sphere's pole on the planet's +Y, the planet frame into this one
        t.rotation = (now.turn * intro.home_turn().inverse()).as_quat()
            * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat((f64::from(pbd_app::planet::planet_radius()) * s) as f32);
    }
    // the far worlds' spheres, in their own system
    for (sphere, mut t, mut vis) in spheres.iter_mut() {
        let l = &voyage.landings[sphere.0];
        let on = l.sys == now.cam.sys && now.visit != Some(sphere.0);
        set(&mut vis, on);
        if !on {
            continue;
        }
        let (p, s) = at(Place {
            sys: l.sys,
            p: l.center,
        });
        t.translation = p;
        t.rotation = now.turn.as_quat();
        t.scale = Vec3::splat((l.radius * s) as f32);
    }
    // the stars: the far ones, and Aubade's while the sky's sun is not drawn
    for (star, mut t, mut vis) in stars.iter_mut() {
        let b = &voyage.bodies[star.body];
        // the visited world's star is the engine's sun
        let visited = now
            .visit
            .is_some_and(|k| voyage.landings[k].star == star.body);
        let on = b.sys == now.cam.sys && (now.parked || b.sys > 0) && !visited;
        set(&mut vis, on);
        if !on {
            continue;
        }
        let (p, s) = at(Place {
            sys: b.sys,
            p: b.center,
        });
        let d = (voyage.to_sys(
            Place {
                sys: b.sys,
                p: b.center,
            },
            now.cam.sys,
        ) - now.cam.p)
            .length();
        t.translation = p;
        if star.glow {
            // M41's: at least 0.6% of its distance, so it stays a point of light
            let r = (b.radius * 2.2).max(d * 0.006) * s;
            t.rotation = now.cam_rot;
            t.scale = Vec3::splat(r as f32);
        } else {
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::splat((b.radius * s) as f32);
        }
    }
    // the air: from inside, the world's sky; from out, a thin limb
    for (shell, mut t, mut vis, material) in shells.iter_mut() {
        let l = &voyage.landings[shell.0];
        // the engine's planet draws its own air
        let on = l.sys == now.cam.sys && now.visit != Some(shell.0);
        set(&mut vis, on);
        if !on {
            continue;
        }
        let (p, s) = at(Place {
            sys: l.sys,
            p: l.center,
        });
        t.translation = p;
        t.scale = Vec3::splat((l.radius * 1.05 * s) as f32);
        let alt = now.cam.p.distance(l.center) - l.radius;
        let k = ((alt - 0.15 * l.radius) / (1.05 * l.radius)).clamp(0.0, 1.0);
        let f = 1.0 - k * k * (3.0 - 2.0 * k);
        let air = l.air_rgb.unwrap_or((0.5, 0.6, 0.8));
        let sky = l.sky_rgb.unwrap_or(air);
        let c = Color::srgb(
            air.0 + (sky.0 - air.0) * f as f32,
            air.1 + (sky.1 - air.1) * f as f32,
            air.2 + (sky.2 - air.2) * f as f32,
        )
        .with_alpha(0.3 + 0.62 * f as f32);
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = c;
        }
    }
    // the dust: streaks as long as the speed, from a fixed field round the camera
    let vel = voyage.to_sys(voyage.ship_at(v + 0.05), ship.sys)
        - voyage.to_sys(voyage.ship_at(v - 0.05), ship.sys);
    let speed = vel.length() / 0.1;
    let opacity = ((speed.max(1.0).log10() - 4.7) / 1.2).clamp(0.0, 0.8) as f32;
    let dir = vel.normalize_or(DVec3::Z);
    let len = (speed * 0.004).min(220.0);
    let mut dust_material = None;
    for (d, mut t, mut vis, material) in dust.iter_mut() {
        set(&mut vis, opacity > 0.0);
        dust_material = Some(material.0.clone());
        if opacity <= 0.0 {
            continue;
        }
        let i = d.0 as u32;
        let base = DVec3::new(h(i, 1), h(i, 2), h(i, 3)) * 600.0;
        let wrap = |x: f64| (x.rem_euclid(600.0)) - 300.0;
        let rel = DVec3::new(
            wrap(base.x - now.cam.p.x),
            wrap(base.y - now.cam.p.y),
            wrap(base.z - now.cam.p.z),
        ) - dir * (len / 2.0);
        let world_dir = (now.turn * dir).as_vec3();
        t.translation = now.cam_render + (now.turn * rel).as_vec3();
        t.rotation = Quat::from_rotation_arc(Vec3::Z, world_dir);
        t.scale = Vec3::new(0.25, 0.25, len as f32);
    }
    if let Some(m) = dust_material.and_then(|h| materials.get_mut(&h)) {
        m.base_color = m.base_color.with_alpha(opacity);
    }
    // the photographs (design 18): flashes from the saucer's rim toward the planet
    let mut burst = (0.0_f32, None);
    for ((from, _), body) in voyage.fly_windows().iter().zip(voyage.fly_bodies()) {
        for dt in pbd_core::intro::PHOTO_AT {
            let k = v - (from + dt);
            if (0.0..0.25).contains(&k) {
                let e = (-k / 0.05).exp() as f32;
                if e > burst.0 {
                    let to_b = (voyage.to_sys(
                        Place {
                            sys: body.sys,
                            p: body.center,
                        },
                        ship.sys,
                    ) - ship.p)
                        .normalize();
                    burst = (e, Some(to_b));
                }
            }
        }
    }
    if now.warming && burst.1.is_none() {
        burst = (0.0, Some(voyage.forward_at(v)));
    }
    for (flash, mut t, mut vis, material) in flashes.iter_mut() {
        set(&mut vis, burst.1.is_some());
        let Some(to_b) = burst.1 else {
            continue;
        };
        let rim = Place {
            sys: ship.sys,
            p: ship.p + to_b * 4.6,
        };
        let (p, _) = at(rim);
        let world = (now.turn * to_b).as_vec3();
        t.translation = p;
        if flash.cone {
            t.rotation = Quat::from_rotation_arc(Vec3::Y, world);
            t.scale = Vec3::new(1.0, 60.0, 1.0);
        } else {
            t.rotation = now.cam_rot;
            t.scale = Vec3::splat(3.0);
        }
        let a = if flash.cone { 0.3 * burst.0 } else { burst.0 };
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = m.base_color.with_alpha(a);
        }
    }
    // the pee break's trickle and rings, in the landing's own frame (M41's kit frame)
    let pee = pee_at(voyage, v);
    let spot = voyage.spot.as_vec3();
    let seq = &voyage.landings[0];
    let go = pee.map_or(0.0, |p| p.2) as f32 * f32::from(u8::from(now.cam.sys == seq.sys));
    let (root, _) = at(Place {
        sys: seq.sys,
        p: seq.center + seq.u * seq.radius,
    });
    let kit_turn = (now.turn * seq.kit_turn()).as_quat();
    // (a visit's lift moves the whole frame, so the offsets round the camera keep it)
    let in_kit = |local: Vec3| root + kit_turn * local;
    for (Trickle(i), mut t, mut vis) in trickles.iter_mut() {
        set(&mut vis, go > 0.0);
        let k = ((*i as f64 / 16.0) + v * 1.6).rem_euclid(1.0) as f32;
        t.translation = in_kit(Vec3::new(
            spot.x + (*i as f32).sin() * 0.02,
            spot.y + 0.8 + k * 0.35 - k * k * 2.2,
            spot.z - 0.25 - k * 1.3,
        ));
    }
    for (Ripple(i), mut t, mut vis, material) in ripples.iter_mut() {
        set(&mut vis, go > 0.0);
        let k = (v * 0.7 + *i as f64 * 0.5).rem_euclid(1.0) as f32;
        t.translation = in_kit(Vec3::new(spot.x, -0.97, spot.z - 1.55));
        t.rotation = kit_turn * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat(0.15 + k * 0.9);
        if let Some(m) = materials.get_mut(&material.0) {
            m.base_color = m.base_color.with_alpha(0.5 * (1.0 - k) * go);
        }
    }
    // the key light: a far system's star, in its colour, from where it stands
    if now.parked {
        let near = voyage
            .landings
            .iter()
            .filter(|l| l.sys == now.cam.sys)
            .min_by(|a, b| {
                a.center
                    .distance(now.cam.p)
                    .total_cmp(&b.center.distance(now.cam.p))
            });
        if let Some(l) = near {
            let star = &voyage.bodies[l.star];
            let toward = (now.turn * (star.center - now.cam.p).normalize()).as_vec3();
            for (mut t, mut light) in sun.iter_mut() {
                // visiting, the light comes from the engine's sun, as the ground's does
                if now.visit.is_none() {
                    *t = Transform::from_translation(toward * 10_000.0)
                        .looking_at(Vec3::ZERO, Vec3::Y);
                }
                light.color = colour(l.star_rgb);
                light.illuminance = l.star_lux;
            }
        }
    }
}

/// Put the key light back as the game has it (its direction is the sky's,
/// set every frame by `scene::follow_sun`).
pub fn restore_light(world: &mut World) {
    let mut q = world.query_filtered::<&mut DirectionalLight, With<super::scene::SunLight>>();
    for mut light in q.iter_mut(world) {
        light.color = Color::WHITE;
        light.illuminance = 15_000.0;
    }
}
