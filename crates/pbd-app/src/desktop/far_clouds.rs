//! The far worlds' clouds and air (`intro-cutscene` design 40; owner,
//! 2026-12-03: "we need to fade those clouds in and better transition the
//! planet ... you do have tht simulation overlay that we can just turn into a
//! texture for cloud cover").
//!
//! - **Painted clouds.** A far world's sphere (design 31) wears a map of the
//!   clouds it will have up close: the live puffs (`pbd_core::cloud_puffs`)
//!   laid out from the simulation's cover (the overlay's Cloud reading,
//!   `atmosphere::cloud_seen`) on the same sites, each seen from above as a
//!   soft disc, baked on a thread into a map laid as the far maps are
//!   (`body_albedo::texel_direction`). Each world's cover is scaled by its
//!   own `cloud_cover`, and a world whose clouds the live pass would not draw
//!   (no air, no haze) has none. Rebaked as the atmosphere publishes.
//! - **The hand-over.** While the far sphere gives way to the engine's
//!   planet over its fixed time (`intro_fade::cross_fade`), the live clouds
//!   are shown by the same share (`sky::set_clouds_shown`), so the painted
//!   ones leave through the screen-door as the live ones come in. Outside the
//!   cutscene all of the live clouds are shown.
//! - **The air.** Round each far world whose look has air, the live dome
//!   itself (`SkyMaterial`, `sky_atmosphere.wgsl`) with the parameters the
//!   live dome has for that world (`sky::dome_air`): at the hand-over one is
//!   hidden as the other is shown and the picture does not change.
//!
//! `PBD_FAR_CLOUDS=0` is a measurement switch (design 40's frame cost): the
//! far worlds are drawn with no painted clouds and no air, and the live
//! clouds are not handed over, so the cost of both can be read off.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_app::sky::{SkyLook, SkyMaterial, SkyParameters};
use pbd_core::atmosphere::Atmosphere;
use pbd_core::cloud_puffs::{Layer, Look, Puff, Site};
use pbd_core::intro::Place;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::body_albedo::{BodyAlbedos, FarBodyMaterial};
use super::intro::{IntroCutscene, IntroNow};
use super::intro_fade::FadeSphere;

/// The cloud map's size, texels: as the far maps (`body_albedo`), so a puff
/// of 60 to 400 m is one to nine texels across on a world of 7.2 km.
pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 512;

/// The least time between bakes while the cutscene drives, and in play
/// (where a far world is hundreds of kilometres out), s.
const REBAKE_S: f64 = 2.0;
const REBAKE_PLAY_S: f64 = 30.0;

/// Whether the far clouds and air are on (`PBD_FAR_CLOUDS=0` turns them
/// off, to measure them).
fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PBD_FAR_CLOUDS").map_or(true, |v| v.trim() != "0"))
}

/// Whether the live clouds pass draws any cloud on a world in `look`: it
/// draws none without air or haze (`clouds_over` in `water.wgsl`), and its
/// cover is scaled by the world's `cloud_cover`.
pub fn shows_clouds(look: &SkyLook) -> bool {
    look.air && look.haze >= 0.5 && look.cloud_cover > 0.0
}

/// Lay a world's puffs out as the live clouds do: each site's look read off
/// the simulation as the cloud map reads it, scaled by the world's cover
/// (`atmosphere::weather_maps`), and the puffs it carries.
pub fn puffs(atmosphere: &Atmosphere, sites: &[Site], layer: &Layer, thin: f32) -> Vec<Puff> {
    let mut out = Vec::new();
    for site in sites {
        let seen = pbd_app::atmosphere::cloud_seen(atmosphere, site.direction);
        let look = Look {
            cover: seen.cover * thin,
            top: seen.top,
            optical_depth: seen.optical_depth * thin,
        };
        pbd_core::cloud_puffs::puffs_at(site, look, layer, &mut out);
    }
    out
}

/// The puffs seen from straight above, `w` by `h`, laid as the far maps
/// are, RGBA bytes row by row from the north: r how much of the ground they
/// cover, g how storm-grey (the puffs' `dark`, by their cover), b nothing,
/// a whole. A puff from above is round (`cloud_puff_vertex`), as dense as
/// its billboard's disc (`cloud_puff_fragment`'s `dens` without its noise),
/// and puffs over one another cover as the composite lays them, "over".
pub fn paint(puffs: &[Puff], w: u32, h: u32) -> Vec<u8> {
    let (wu, hu) = (w as usize, h as usize);
    let pi = std::f32::consts::PI;
    let rows: Vec<(f32, f32)> = (0..h)
        .map(|r| {
            let lat = pi / 2.0 - (r as f32 + 0.5) / h as f32 * pi;
            (lat.sin(), lat.cos())
        })
        .collect();
    let cols: Vec<(f32, f32)> = (0..w)
        .map(|c| {
            let lon = (c as f32 + 0.5) / w as f32 * std::f32::consts::TAU;
            (lon.sin(), lon.cos())
        })
        .collect();
    let mut clear = vec![1.0f32; wu * hu];
    let mut dark = vec![0.0f32; wu * hu];
    let mut weight = vec![0.0f32; wu * hu];
    let smooth = |e0: f32, e1: f32, x: f32| {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for puff in puffs {
        let r = puff.centre.length();
        if r <= 0.0 || puff.opacity <= 0.0 {
            continue;
        }
        let c = puff.centre / r;
        // its angular radius, and where its middle lies on the map
        let reach = (puff.radius_across_m / r).min(1.0);
        let lat = c.y.clamp(-1.0, 1.0).asin();
        let lon = (-c.z).atan2(c.x).rem_euclid(std::f32::consts::TAU);
        let row_of = |lat: f32| (pi / 2.0 - lat) / pi * h as f32 - 0.5;
        let r0 = row_of((lat + reach).min(pi / 2.0)).floor().max(0.0) as usize;
        let r1 = (row_of((lat - reach).max(-pi / 2.0)).ceil().max(0.0) as usize).min(hu - 1);
        let col = lon / std::f32::consts::TAU * w as f32 - 0.5;
        for (row, &(sin_lat, cos_lat)) in rows.iter().enumerate().take(r1 + 1).skip(r0) {
            let span = if cos_lat * pi <= reach * 1.5 {
                w as f32
            } else {
                (reach / cos_lat.max(1e-3) * w as f32 / std::f32::consts::TAU).min(w as f32) + 1.0
            };
            let (from, to) = if span >= w as f32 * 0.5 {
                (0i64, w as i64 - 1)
            } else {
                ((col - span).floor() as i64, (col + span).ceil() as i64)
            };
            for k in from..=to {
                let cc = k.rem_euclid(w as i64) as usize;
                let (sin_lon, cos_lon) = cols[cc];
                let d = Vec3::new(cos_lat * cos_lon, sin_lat, -cos_lat * sin_lon);
                let t = d.dot(c).clamp(-1.0, 1.0).acos() / reach.max(1e-6);
                if t >= 1.0 {
                    continue;
                }
                let dens = (1.0 - smooth(0.45, 1.0, t)) * (1.0 - smooth(0.8, 1.0, t));
                let a = (dens * puff.opacity).clamp(0.0, 1.0);
                let i = row * wu + cc;
                clear[i] *= 1.0 - a;
                dark[i] += a * puff.dark;
                weight[i] += a;
            }
        }
    }
    let mut out = vec![0u8; wu * hu * 4];
    for (i, px) in out.chunks_exact_mut(4).enumerate() {
        let grey = if weight[i] > 0.0 {
            dark[i] / weight[i]
        } else {
            0.0
        };
        px[0] = ((1.0 - clear[i]) * 255.0).round() as u8;
        px[1] = (grey.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = 0;
        px[3] = 255;
    }
    out
}

fn image(level0: &[u8], w: u32, h: u32) -> Image {
    let (data, levels) = pbd_app::mips::chain(level0, w, h, false);
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        Vec::new(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// One world's bake: its generator, the layer its puffs stand in and its
/// cover multiplier.
#[derive(Clone, Copy)]
struct Job {
    generator: u32,
    layer: Layer,
    thin: f32,
}

/// The far clouds' maps by generator, and the bake under way.
#[derive(Resource, Default)]
#[allow(clippy::type_complexity)]
pub struct FarClouds {
    maps: BTreeMap<u32, Handle<Image>>,
    looks: BTreeMap<u32, SkyLook>,
    task: Option<Task<Vec<(u32, Vec<u8>, usize)>>>,
    baked_of: Option<u64>,
    last_s: Option<f64>,
    sites: Option<(f32, f32, Arc<Vec<Site>>)>,
}

impl FarClouds {
    /// A generator's look, read once.
    fn look(&mut self, generator: u32) -> SkyLook {
        *self
            .looks
            .entry(generator)
            .or_insert_with(|| super::intro_planet::sky_look(generator))
    }
}

/// Bake the far clouds when the atmosphere has a new state, for every
/// generator a far world wears whose live clouds are drawn; take them in
/// when baked.
#[allow(clippy::too_many_arguments)]
pub fn bake(
    mut far: ResMut<FarClouds>,
    albedos: Res<BodyAlbedos>,
    air: Option<Res<pbd_app::atmosphere::Air>>,
    settings: Res<pbd_app::config::WeatherSettings>,
    intro: Res<IntroCutscene>,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
) {
    if !enabled() {
        return;
    }
    if let Some(task) = far.task.as_mut() {
        let Some(done) = block_on(future::poll_once(task)) else {
            return;
        };
        far.task = None;
        for (generator, map, count) in done {
            debug!("FAR_CLOUDS generator {generator}: {count} puffs");
            let handle = images.add(image(&map, WIDTH, HEIGHT));
            far.maps.insert(generator, handle);
        }
    }
    let Some(air) = air else {
        return;
    };
    let mut generators: Vec<u32> = albedos.worn().iter().map(|(g, _)| *g).collect();
    generators.sort_unstable();
    generators.dedup();
    let generators: Vec<u32> = generators
        .into_iter()
        .filter(|g| {
            let look = far.look(*g);
            shows_clouds(&look)
        })
        .collect();
    if generators.is_empty() {
        return;
    }
    let now = time.elapsed_secs_f64();
    let gap = if intro.driving() {
        REBAKE_S
    } else {
        REBAKE_PLAY_S
    };
    let missing = generators.iter().any(|g| !far.maps.contains_key(g));
    let stale = far.baked_of != Some(air.generation) && far.last_s.is_none_or(|t| now - t >= gap);
    if !missing && !stale {
        return;
    }
    // the sites the drawn puffs stand on (`planet_cloud_puffs`)
    let (radius, spacing) = (
        pbd_app::planet::cloud_puff_sites_radius(),
        settings.cloud_puff_spacing_m,
    );
    if far
        .sites
        .as_ref()
        .is_none_or(|(r, s, _)| *r != radius || *s != spacing)
    {
        far.sites = Some((
            radius,
            spacing,
            Arc::new(pbd_core::cloud_puffs::sites(radius, spacing)),
        ));
    }
    let Some((_, _, sites)) = far.sites.clone() else {
        return;
    };
    let jobs: Vec<Job> = generators
        .iter()
        .filter_map(|&generator| {
            let world = pbd_core::planet_gen::TerrainConfig::for_generator(generator)?.radius_m;
            let look = far.look(generator);
            Some(Job {
                generator,
                layer: Layer {
                    // the live layer over that world (`sky::cloud_radius`)
                    base_radius_m: world
                        + (pbd_app::sky::cloud_radius() - pbd_app::planet::planet_radius()),
                    thickness_m: pbd_app::sky::CLOUD_THICKNESS,
                    spacing_m: spacing,
                    opacity: settings.cloud_puff_opacity,
                    deck_floor: settings.cloud_deck_floor,
                    optical_depth_scale: settings.cloud_puff_optical_depth,
                },
                thin: look.cloud_cover.clamp(0.0, 1.0),
            })
        })
        .collect();
    let atmosphere: Arc<Atmosphere> = air.now.clone();
    far.baked_of = Some(air.generation);
    far.last_s = Some(now);
    far.task = Some(AsyncComputeTaskPool::get().spawn(async move {
        jobs.iter()
            .map(|job| {
                let laid = puffs(&atmosphere, &sites, &job.layer, job.thin);
                (job.generator, paint(&laid, WIDTH, HEIGHT), laid.len())
            })
            .collect()
    }));
}

/// Give each far world's material its clouds (and the fade sphere the
/// visited world's), changing a material only when its clouds change.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn dress(
    far: Res<FarClouds>,
    albedos: Res<BodyAlbedos>,
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    settings: Res<pbd_app::config::WeatherSettings>,
    fades: Query<&MeshMaterial3d<FarBodyMaterial>, With<FadeSphere>>,
    mut materials: ResMut<Assets<FarBodyMaterial>>,
    mut airs: Local<BTreeMap<u32, [Vec4; 3]>>,
) {
    if !enabled() {
        return;
    }
    let mut wear = |id: AssetId<FarBodyMaterial>, generator: Option<u32>| {
        let map = generator.and_then(|g| far.maps.get(&g)).cloned();
        let clouds = Vec4::new(
            if map.is_some() { 1.0 } else { 0.0 },
            settings.cloud_puff_wrap,
            settings.cloud_sun,
            settings.cloud_ambient_sky,
        );
        // the city's glow under its clouds, as the live puffs take it, and
        // the world's own fog, as the live water pass draws it (design 52)
        let [city, fog, fog_colour] = generator.map_or([Vec4::ZERO; 3], |g| {
            *airs.entry(g).or_insert_with(|| {
                let look = super::intro_planet::sky_look(g);
                // MEASUREMENT: `PBD_HEIGHT_FOG=0` hides the live fog
                // (`planet_water`), and here the far sphere's with it
                let fog_off = std::env::var("PBD_HEIGHT_FOG").is_ok_and(|v| v == "0");
                [
                    look.city_air.extend(0.0),
                    if fog_off {
                        Vec4::ZERO
                    } else {
                        look.fog.extend(0.0).extend(0.0)
                    },
                    look.fog_color.extend(0.0),
                ]
            })
        });
        if materials.get(id).is_some_and(|m| {
            m.extension.cloud_map != map
                || m.extension.clouds != clouds
                || m.extension.city != city
                || m.extension.fog != fog
        }) && let Some(m) = materials.get_mut(id)
        {
            m.extension.cloud_map = map;
            m.extension.clouds = clouds;
            m.extension.city = city;
            m.extension.fog = fog;
            m.extension.fog_colour = fog_colour;
        }
    };
    for &(generator, id) in albedos.worn() {
        wear(id, Some(generator));
    }
    let visiting = intro
        .voyage()
        .zip(now.0.as_ref())
        .and_then(|(voyage, now)| Some(voyage.landings.get(now.visit?)?.generator));
    for material in &fades {
        wear(material.0.id(), visiting);
    }
}

/// The live clouds shown by the share of the far sphere gone while one
/// gives way to the other (`intro_fade::cross_fade`'s screen-door), all of
/// them otherwise.
pub fn hand_over(
    intro: Res<IntroCutscene>,
    fades: Query<(&MeshMaterial3d<FarBodyMaterial>, &Visibility), With<FadeSphere>>,
    materials: Res<Assets<FarBodyMaterial>>,
    mut last: Local<Option<f32>>,
) {
    let shown = if enabled() && intro.voyage().is_some() {
        fades
            .iter()
            .find(|(_, v)| **v != Visibility::Hidden)
            .and_then(|(m, _)| materials.get(&m.0))
            .map_or(1.0, |m| m.extension.look.x.clamp(0.0, 1.0))
    } else {
        1.0
    };
    if *last != Some(shown) {
        *last = Some(shown);
        pbd_app::sky::set_clouds_shown(shown);
    }
}

/// MEASUREMENT (design 40's stills): `PBD_SHOTS_NO_UI=1` hides every UI
/// root, so a hand-over behind the dialog bar can be shot. Changes nothing
/// drawn in the world.
pub fn hide_ui(mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("PBD_SHOTS_NO_UI").is_ok_and(|v| v.trim() == "1")) {
        return;
    }
    for mut v in &mut roots {
        v.set_if_neq(Visibility::Hidden);
    }
}

/// The live dome round a far world (by its landing), and its world's look.
#[derive(Component)]
pub struct FarAir {
    landing: usize,
    look: SkyLook,
}

/// A dome round each far world whose look has air, as the voyage starts.
pub fn spawn_air(
    mut commands: Commands,
    intro: Res<IntroCutscene>,
    domes: Query<(), With<FarAir>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut far: ResMut<FarClouds>,
) {
    if !enabled() || !domes.is_empty() {
        return;
    }
    let Some(voyage) = intro.voyage().filter(|_| intro.driving()) else {
        return;
    };
    let mesh = meshes.add(Sphere::new(1.0).mesh().uv(96, 64));
    // MEASUREMENT (design 40's frame cost): `PBD_FAR_AIR_COPIES=<n>` draws
    // each far dome n times over, so its GPU cost shows past the frame's
    // other limits on a Mac, where no pass can be timed inside Bevy's main
    // passes. One otherwise.
    let copies = std::env::var("PBD_FAR_AIR_COPIES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 1000);
    for (landing, l) in voyage.landings.iter().enumerate() {
        let look = far.look(l.generator);
        if !look.air {
            continue;
        }
        for _ in 0..copies {
            commands.spawn((
                Name::new(format!("Far air: {}", l.id)),
                FarAir { landing, look },
                super::intro_worlds::WorldsUi,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(materials.add(SkyMaterial {
                    parameters: SkyParameters {
                        center_radius: Vec4::ZERO,
                        atmosphere: Vec4::ZERO,
                        sun: Vec4::ZERO,
                        scatter: Vec4::ZERO,
                        city: Vec4::ZERO,
                    },
                })),
                Transform::from_xyz(0.0, -1.0e6, 0.0),
                Visibility::Hidden,
                bevy::camera::visibility::NoFrustumCulling,
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
            ));
        }
    }
}

/// The cover the live dome will grey by when the world is the engine's
/// planet: the weather's cover over the camera there (`weather::follow`:
/// the shown pair's cloud cell at the camera's way from the centre, in the
/// world's planet frame), scaled by the world's own cover, none without air.
fn cover_over(air: &pbd_app::atmosphere::Air, look: &SkyLook, way: Vec3) -> f32 {
    if !look.air || !way.is_finite() || way == Vec3::ZERO {
        return 0.0;
    }
    let shown = &air.shown;
    let a = pbd_core::weather::cloud_cell(shown.from(), way).cover;
    let b = pbd_core::weather::cloud_cell(shown.to(), way).cover;
    (a + (b - a) * shown.t) * look.cloud_cover.clamp(0.0, 1.0)
}

/// The far domes placed where their worlds are drawn (as
/// `intro_worlds::place` places the far spheres), each with the live dome's
/// parameters for its world, lit from where the key light comes from.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn place_air(
    intro: Res<IntroCutscene>,
    now: Res<IntroNow>,
    physics: Res<pbd_app::PhysicsFrame>,
    render: Res<pbd_app::planet::PlanetRenderFrame>,
    weather: Res<pbd_app::weather::Weather>,
    air: Option<Res<pbd_app::atmosphere::Air>>,
    live: Option<Res<super::intro_planet::LivePlanet>>,
    settings: Res<pbd_app::config::WeatherSettings>,
    water: Res<pbd_app::config::WaterSettings>,
    sun: Query<&Transform, (With<super::scene::SunLight>, Without<FarAir>)>,
    mut domes: Query<(
        &FarAir,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<SkyMaterial>,
    )>,
    mut materials: ResMut<Assets<SkyMaterial>>,
    mut logged: Local<i64>,
) {
    let (Some(voyage), Some(now)) = (intro.voyage(), now.0) else {
        for (_, _, mut vis, _) in &mut domes {
            vis.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let toward = sun.iter().next().map_or(Vec3::Y, |t| *t.back());
    for (dome, mut t, mut vis, material) in &mut domes {
        let l = &voyage.landings[dome.landing];
        // the engine's planet draws its own air
        let on = l.sys == now.cam.sys && now.visit != Some(dome.landing);
        vis.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if !on {
            continue;
        }
        let (p, s) = super::intro_worlds::render_at(
            &now,
            voyage,
            Place {
                sys: l.sys,
                p: l.center,
            },
            |q| super::intro::render_of(q, &physics, &render),
        );
        // the cover over the camera on that world, as its dome will have
        // it once it is the engine's planet
        let cover = air
            .as_ref()
            .zip(
                live.as_ref()
                    .and_then(|live| live.visit_frame(dome.landing)),
            )
            .map_or(weather.cover, |(air, frame)| {
                let way = (frame.turn * (now.cam.p - l.center)).normalize_or_zero();
                cover_over(air, &dome.look, way.as_vec3())
            });
        let wanted = far_dome(
            p,
            l.radius * s,
            &dome.look,
            &settings,
            water.depth_offset_m * s as f32,
            cover,
            toward,
        );
        let half = (intro.shown_t() * 2.0).floor() as i64;
        if *logged != half {
            *logged = half;
            info!(
                "FAR_AIR t={:.1} world {}: {:.0} km out, cover over the camera {:.2} (the weather's here {:.2}), sun {:.2}",
                intro.shown_t(),
                dome.landing,
                now.cam.p.distance(l.center) / 1000.0,
                cover,
                weather.cover,
                toward
            );
        }
        t.translation = p;
        t.rotation = Quat::IDENTITY;
        t.scale = Vec3::splat(wanted.atmosphere.x);
        if materials
            .get(&material.0)
            .is_some_and(|m| m.parameters != wanted)
            && let Some(m) = materials.get_mut(&material.0)
        {
            m.parameters = wanted;
        }
    }
}

/// The live dome's parameters for a world of `radius` (render metres) in
/// `look`, centred at `center`, its sea `depth_offset` under its radius as
/// the live dome's (`sky::solid_radius`), its shell `look.shell` of the
/// radius over it (`sky::atmosphere_radius`), under `cover`, lit from
/// `sun`.
pub fn far_dome(
    center: Vec3,
    radius: f64,
    look: &SkyLook,
    settings: &pbd_app::config::WeatherSettings,
    depth_offset: f32,
    cover: f32,
    sun: Vec3,
) -> SkyParameters {
    let mut parameters = SkyParameters {
        center_radius: center.extend(radius as f32 - depth_offset),
        atmosphere: Vec4::new(
            (radius * (1.0 + f64::from(look.shell.max(0.01)))) as f32,
            pbd_app::sky::DOME_SCALE_HEIGHT,
            0.0,
            0.0,
        ),
        sun: Vec4::ZERO,
        scatter: Vec4::ZERO,
        city: Vec4::ZERO,
    };
    pbd_app::sky::dome_air(&mut parameters, settings, cover, look, sun);
    parameters
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A far world's dome is the live dome's for that world: the same
    /// radii, scatter, Rayleigh, Mie and sun as the engine's dome gets once
    /// it is the live planet (`sky::dome_air` and the shell's radius).
    #[test]
    fn the_far_dome_is_the_live_dome() {
        let settings = pbd_app::config::WeatherSettings::default();
        let look = super::super::intro_planet::sky_look(4004);
        assert!(look.air && (look.shell - 0.1).abs() < 1e-6, "Metropoline");
        let sun = Vec3::new(0.3, 0.8, 0.52).normalize();
        let far = far_dome(Vec3::ZERO, 9600.0, &look, &settings, 0.4, 0.25, sun);
        let mut live = far;
        pbd_app::sky::dome_air(&mut live, &settings, 0.25, &look, sun);
        assert_eq!(far, live);
        assert!((far.atmosphere.x - 9600.0 * 1.1).abs() < 1e-2);
        assert!((far.center_radius.w - 9599.6).abs() < 1e-2);
        assert_eq!(far.scatter, look.scatter);
        let (rayleigh, mie, radiance) = pbd_app::sky::overcast_scatter(&settings, 0.25);
        assert!((far.atmosphere.z - rayleigh * look.rayleigh).abs() < 1e-6);
        assert!((far.atmosphere.w - mie * look.mie).abs() < 1e-6);
        assert_eq!(far.sun, sun.extend(radiance));
    }

    /// The live clouds come in by the share the clouds pass is handed: all
    /// of them in play, none held back; the composite lays that share of
    /// the cloud and its near fog over the scene.
    #[test]
    fn the_live_clouds_come_in_by_the_share_handed_over() {
        let water = include_str!("../../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
        assert!(water.contains("let shown = 1.0 - clamp(view.haze_weather.w, 0.0, 1.0);"));
        assert!(water.contains("let cloud = upsampled*air*shown;"));
        assert!(water.contains("own *= shown;"));
        assert!(water.contains("(1.0 - exp(-max(fog.a, 0.0)*slab))*shown"));
        assert_eq!(pbd_app::sky::clouds_held(), 0.0, "all of them in play");
        pbd_app::sky::set_clouds_shown(0.25);
        assert!((pbd_app::sky::clouds_held() - 0.75).abs() < 1e-6);
        pbd_app::sky::set_clouds_shown(1.0);
        assert_eq!(pbd_app::sky::clouds_held(), 0.0);
        let far = include_str!("../../../../assets/shaders/far_body.wgsl").replace("\r\n", "\n");
        assert!(far.contains("@binding(102) var cloud_map: texture_2d<f32>;"));
        assert!(far.contains("colour = mix(colour, lit, cover);"));
    }

    /// The clouds are drawn on a far world only where the live pass draws
    /// them: Sequoia's and Solaria's, Metropoline's few, none on Necromoria.
    #[test]
    fn far_clouds_only_where_the_live_ones_are() {
        let look = super::super::intro_planet::sky_look;
        assert!(shows_clouds(&look(1003)));
        assert!(shows_clouds(&look(3003)));
        assert!(shows_clouds(&look(4004)));
        assert!(!shows_clouds(&look(2003)), "Necromoria: no haze, no cloud");
    }

    /// The painted map is the puffs: covered under a puff's middle, clear
    /// away from every puff, laid where `texel_direction` lays the far maps.
    #[test]
    fn the_map_paints_each_puff_where_it_stands() {
        let (w, h) = (256, 128);
        let at = super::super::body_albedo::texel_direction(40, 50, w, h);
        let puff = Puff {
            centre: at * 7500.0,
            radius_across_m: 600.0,
            radius_up_m: 100.0,
            dark: 0.5,
            opacity: 0.9,
            base_radius_m: 7500.0,
            top_radius_m: 7700.0,
            seed: 0.0,
            cover: 1.0,
        };
        let map = paint(&[puff], w, h);
        let px = |c: u32, r: u32| {
            let i = ((r * w + c) * 4) as usize;
            (map[i], map[i + 1])
        };
        let (cover, grey) = px(40, 50);
        assert!(cover > 200, "covered under its middle: {cover}");
        assert!((i32::from(grey) - 128).abs() <= 1, "its grey: {grey}");
        assert_eq!(px(40 + w / 2, 50).0, 0, "clear across the world");
        assert_eq!(px(40, 50 + 20).0, 0, "clear 20 texels south");
        // and it wraps across the map's seam
        let seam = super::super::body_albedo::texel_direction(0, 64, w, h);
        let map = paint(
            &[Puff {
                centre: seam * 7500.0,
                ..puff
            }],
            w,
            h,
        );
        assert!(
            map[((64 * w + (w - 1)) * 4) as usize] > 100,
            "west of the seam"
        );
        assert!(map[((64 * w + 1) * 4) as usize] > 100, "east of the seam");
    }
}
