//! The worlds seen from afar, in their own ground's colours (`intro-cutscene`
//! design 31; owner, 2026-12-03: "We need to bake the planet atlas as a
//! texture and use that as albedo of planet material from a distance. Not
//! make up pixel art textures").
//!
//! A world with a generator is drawn from afar as a sphere in a map baked
//! from the world itself: for each texel, the ground the world map reads
//! (`pbd_core::map::base_texel`: its altitude, biome and top block), in the
//! world map's own colours for it (`world_map::Palette`: each top block in
//! its tile's mean, from the sheets the world draws with), and the sea by its
//! depth in the world's own water (`shallow_color` easing to `deep_color`
//! over `shallow_depth_m`, the water pass's albedo). Laid as Bevy's UV
//! sphere lays its texture, its pole the planet frame's +Y. Sampled linear
//! with a mip chain: it is the world's colour, not a pixel picture.
//!
//! Baked on threads, once a generator, when first asked for; a body drawn
//! before its bake is in keeps its material's flat colour.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_app::world_map::Palette;
use pbd_core::planet_gen::TerrainConfig;
use std::collections::BTreeMap;

/// The map's size, texels: 1024 round the equator (a world of 7.2 km is
/// 44 m a texel there), half as many from pole to pole.
pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 512;

const LOOKS_RON: &str = include_str!("../../../../assets/config/world_looks.ron");

#[derive(serde::Deserialize)]
struct Looks {
    worlds: Vec<WorldLook>,
}

/// The parts of a world's look (`world_looks.ron`) its far map reads.
#[derive(serde::Deserialize)]
struct WorldLook {
    generator: u32,
    #[serde(default)]
    also: Vec<u32>,
    sheets: (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    ),
    deep_color: (f32, f32, f32),
    #[serde(default)]
    shallow_color: Option<(f32, f32, f32)>,
}

/// What a world's far map is coloured from.
#[derive(Clone, Debug)]
struct Source {
    /// Its biomes' sheets, in `Biome` order; none for Tenebris's own.
    sheets: Option<[String; 8]>,
    deep: [f32; 3],
    shallow: [f32; 3],
    shallow_depth_m: f32,
}

fn source(generator: u32) -> Result<Source, String> {
    let path = pbd_app::paths::assets_dir().join("config/water.ron");
    let water: pbd_app::config::WaterSettings = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|t| ron::from_str(&t).map_err(|e| format!("{}: {e}", path.display())))?;
    let looks: Looks = ron::from_str(LOOKS_RON).map_err(|e| e.to_string())?;
    let v = |c: (f32, f32, f32)| [c.0, c.1, c.2];
    Ok(
        match looks
            .worlds
            .into_iter()
            .find(|l| l.generator == generator || l.also.contains(&generator))
        {
            Some(l) => {
                let s = l.sheets;
                Source {
                    sheets: Some([s.0, s.1, s.2, s.3, s.4, s.5, s.6, s.7]),
                    deep: v(l.deep_color),
                    shallow: l.shallow_color.map_or(water.shallow_color, v),
                    shallow_depth_m: water.shallow_depth_m,
                }
            }
            None => Source {
                sheets: None,
                deep: water.deep_color,
                shallow: water.shallow_color,
                shallow_depth_m: water.shallow_depth_m,
            },
        },
    )
}

/// The way from the centre to texel `(col, row)`'s middle, planet frame,
/// as Bevy's UV sphere lays its texture once its +Z is turned onto +Y.
pub fn texel_direction(col: u32, row: u32, w: u32, h: u32) -> Vec3 {
    let lat = std::f32::consts::FRAC_PI_2 - (row as f32 + 0.5) / h as f32 * std::f32::consts::PI;
    let lon = (col as f32 + 0.5) / w as f32 * std::f32::consts::TAU;
    let m = Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
    Vec3::new(m.x, m.z, -m.y).normalize()
}

fn to_srgb(l: f32) -> f32 {
    let l = l.max(0.0);
    255.0
        * if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        }
}

fn to_linear(s: f32) -> f32 {
    let s = (s / 255.0).max(0.0);
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// A green top's colour under a garden world's meadows (`intro-cutscene`
/// design 54): `pbd_core::meadows`' shade at the texel's place, in linear
/// light, as the terrain draws it near. The wildflower cells are left out:
/// the flowered meadow's mean is within 5 % of the meadow's.
fn meadow(cfg: &TerrainConfig, direction: Vec3, t: &pbd_core::map::Texel, c: [f32; 3]) -> [f32; 3] {
    use pbd_core::terrain::Material;
    if cfg.meadows.is_none()
        || !matches!(
            t.top,
            Material::Grass | Material::DryGrass | Material::JungleGrass
        )
    {
        return c;
    }
    let p = direction.normalize() * cfg.radius_m;
    let s = pbd_core::meadows::shade_for(cfg.meadows, p, t.altitude_m + cfg.sea_level_m, t.biome);
    std::array::from_fn(|k| to_srgb(to_linear(c[k]) * s[k]))
}

/// A ground's colour in a forest edge's band (`intro-cutscene` design 58):
/// moved toward the band's other side's ground by the weight the terrain
/// draws it with near (`pbd_core::forest_edge::ground_weight` on the
/// record's level), as a ratio of the two biomes' ground tiles' means, in
/// linear light.
fn edge(
    cfg: &TerrainConfig,
    direction: Vec3,
    t: &pbd_core::map::Texel,
    palette: &Palette,
    c: [f32; 3],
) -> [f32; 3] {
    use pbd_core::terrain::Material;
    if cfg.forest_edge.is_none()
        || !matches!(
            t.top,
            Material::Grass | Material::DryGrass | Material::JungleGrass | Material::Sand
        )
    {
        return c;
    }
    let surface = t.altitude_m + cfg.sea_level_m;
    let Some(band) = pbd_core::forest_edge::band(cfg, direction.normalize(), surface, t.biome)
    else {
        return c;
    };
    let density = |b: pbd_core::planet_gen::Biome| cfg.trees.density[b as usize] as f32;
    let level = pbd_core::flora::EDGE_LEVELS[pbd_core::flora::edge_level(band.density) as usize];
    let w =
        pbd_core::forest_edge::ground_weight(density(t.biome), density(band.other), level as f32);
    let (mine, theirs) = (
        palette.biome_ground(t.biome),
        palette.biome_ground(band.other),
    );
    std::array::from_fn(|k| {
        let ratio = to_linear(theirs[k]) / to_linear(mine[k]).max(0.02);
        to_srgb(to_linear(c[k]) * (1.0 + (ratio - 1.0) * w))
    })
}

/// A forested texel's colour from afar (`intro-cutscene` design 58, the
/// far canopy): its trees' crown colour over the share of the ground they
/// cover seen from above, as the terrain draws it where its trees are not
/// drawn (`planet_surface.wgsl`'s `canopy_ground`), in linear light.
fn canopy(
    cfg: &TerrainConfig,
    direction: Vec3,
    t: &pbd_core::map::Texel,
    canopies: &[Option<pbd_core::tree_kit::Canopy>; 8],
    c: [f32; 3],
) -> [f32; 3] {
    use pbd_core::terrain::Material;
    if pbd_app::planet::canopy_off() {
        return c;
    }
    let b = t.biome as usize;
    let Some(canopy) = canopies[b] else {
        return c;
    };
    let ground = cfg.trees.ground[b];
    let stands = match t.top {
        Material::Grass | Material::DryGrass | Material::JungleGrass => true,
        Material::Sand => ground & 1 << 1 != 0,
        Material::Snow => ground & 1 << 6 != 0,
        _ => false,
    };
    if !stands || t.altitude_m < 0.0 {
        return c;
    }
    let surface = t.altitude_m + cfg.sea_level_m;
    let d = direction.normalize();
    // The record's density: the band's level, or the table's (as thinned
    // by a tree line).
    let mut density = cfg.trees.density[b] as f32;
    if let Some(band) = pbd_core::forest_edge::band(cfg, d, surface, t.biome) {
        density =
            pbd_core::flora::EDGE_LEVELS[pbd_core::flora::edge_level(band.density) as usize] as f32;
    } else if let (thin, _) = pbd_core::mountain::tree_line(cfg, surface, t.biome)
        && thin > 0
    {
        density = density * (15 - thin) as f32 / 15.0;
    }
    let w = cfg.cell_width_m();
    let cell_m2 = 0.5 * 3f32.sqrt() * w * w;
    let cover = pbd_core::tree_kit::canopy_cover(density, &canopy, cell_m2, 0.0);
    let shade = pbd_core::meadows::shade_for(cfg.meadows, d * cfg.radius_m, surface, t.biome);
    let crown: [f32; 3] = std::array::from_fn(|k| {
        canopy.colour[k] * (1.0 + (shade[k] - 1.0) * pbd_core::meadows::CROWN)
    });
    pbd_core::tree_kit::canopy_over(c.map(to_linear), crown, cover).map(to_srgb)
}

/// A world's far map, `w` by `h`, RGBA sRGB, row by row from the north.
pub fn bake(generator: u32, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let cfg = TerrainConfig::for_generator(generator)
        .ok_or_else(|| format!("no generator {generator}"))?;
    let src = source(generator)?;
    let dir = pbd_app::world_map::tileset_dir();
    let palette = match &src.sheets {
        Some(s) => Palette::load_sheets(&dir, std::array::from_fn(|i| s[i].as_str()))?,
        None => Palette::load(&dir)?,
    };
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 8) as u32;
    let rows_each = h.div_ceil(threads);
    // The far canopy (design 58): each biome's trees' crowns, from the kit.
    let kit = pbd_app::planet::tree_kit();
    let cell_m2 = 0.5 * 3f32.sqrt() * cfg.cell_width_m() * cfg.cell_width_m();
    let canopies: [Option<pbd_core::tree_kit::Canopy>; 8] = std::array::from_fn(|b| {
        let density = cfg.trees.density[b] as f32;
        pbd_core::tree_kit::canopy(kit, cfg.flora.roster(), b, density, cell_m2)
    });
    let mut out = vec![0u8; (w * h * 4) as usize];
    std::thread::scope(|scope| {
        for (k, part) in out.chunks_mut((rows_each * w * 4) as usize).enumerate() {
            let (cfg, src, palette) = (&cfg, &src, &palette);
            let canopies = &canopies;
            scope.spawn(move || {
                let first = k as u32 * rows_each;
                for (i, px) in part.chunks_exact_mut(4).enumerate() {
                    let (col, row) = (i as u32 % w, first + i as u32 / w);
                    let direction = texel_direction(col, row, w, h);
                    let t = pbd_core::map::base_texel(cfg, direction);
                    let c = if t.sea {
                        let depth = (cfg.sea_level_m - t.altitude_m).max(0.0);
                        let k = 1.0 - (-depth / src.shallow_depth_m.max(0.1)).exp();
                        std::array::from_fn::<f32, 3, _>(|c| {
                            to_srgb(src.shallow[c] + (src.deep[c] - src.shallow[c]) * k)
                        })
                    } else {
                        let c = meadow(cfg, direction, &t, palette.ground_colour(&t));
                        let c = edge(cfg, direction, &t, palette, c);
                        canopy(cfg, direction, &t, canopies, c)
                    };
                    px[..3].copy_from_slice(&c.map(|v| v.round().clamp(0.0, 255.0) as u8));
                    px[3] = 255;
                }
            });
        }
    });
    Ok(out)
}

/// An ecumenopolis's night map (`intro-cutscene` design 52), `w` by `h`,
/// RGBA sRGB, laid as [`bake`]'s: for each texel what its night side burns
/// seen from afar (`pbd_app::ecumenopolis::far_night`: the painted field's
/// mean by district over the city, the boats' lights over the sea). `None`
/// for a world that is not one. Its emissive, burnt by the night's share in
/// `far_body.wgsl`.
pub fn bake_night(generator: u32, w: u32, h: u32) -> Option<Vec<u8>> {
    let cfg = TerrainConfig::for_generator(generator)?;
    cfg.ecumenopolis?;
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .clamp(1, 8) as u32;
    let rows_each = h.div_ceil(threads);
    let mut out = vec![0u8; (w * h * 4) as usize];
    std::thread::scope(|scope| {
        for (k, part) in out.chunks_mut((rows_each * w * 4) as usize).enumerate() {
            let cfg = &cfg;
            scope.spawn(move || {
                let first = k as u32 * rows_each;
                for (i, px) in part.chunks_exact_mut(4).enumerate() {
                    let (col, row) = (i as u32 % w, first + i as u32 / w);
                    let c = pbd_app::ecumenopolis::far_night(cfg, texel_direction(col, row, w, h));
                    px[..3].copy_from_slice(&c.map(|v| to_srgb(v).round().clamp(0.0, 255.0) as u8));
                    px[3] = 255;
                }
            });
        }
    });
    Some(out)
}

/// A baked map as an image: its mip chain, linear filtering, repeating
/// round the equator.
pub fn image(level0: &[u8], w: u32, h: u32) -> Image {
    let (data, levels) = pbd_app::mips::chain(level0, w, h, true);
    let mut image = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        Vec::new(),
        TextureFormat::Rgba8UnormSrgb,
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

/// A far world's look (`far_body.wgsl`): lit as the terrain is, in its
/// units, and drawn through the terrain's screen-door. `look.x` the share of
/// it gone (0 whole), `look.y` the share of the star it sees (1 full sun).
/// Its clouds (design 40, `far_clouds`): `cloud_map` the live puffs as seen
/// from above (r their cover, g how storm-grey), `clouds.x` one while it has
/// them, `clouds.y` the puffs' light wrap.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct FarBody {
    #[uniform(100)]
    pub look: Vec4,
    #[uniform(101)]
    pub clouds: Vec4,
    #[texture(102)]
    #[sampler(103)]
    pub cloud_map: Option<Handle<Image>>,
    /// A lit city's glow at night under its painted clouds, RGB, as the
    /// live puffs take it (`intro-cutscene` design 52); zero on every world
    /// without one.
    #[uniform(104)]
    pub city: Vec4,
    /// The world's own fog (design 52 round 2), as the live planet's water
    /// pass draws it (`water.wgsl`'s `world_fog`): x its extinction at the
    /// ground per m, y its fall-off m (zeros: none); and its colour, rgb.
    #[uniform(105)]
    pub fog: Vec4,
    #[uniform(106)]
    pub fog_colour: Vec4,
    /// The sky's light on level ground, clear then under a full deck, at
    /// nine heights of the sun (`pbd_app::planet::far_sky_fill`), and how
    /// the cloud takes the sun and the sky (x the cloud's shadow, y the
    /// overcast's dimming of the sky, z one once set): the terrain's own
    /// terms, so the far sphere is lit as the ground under it is
    /// (`intro-cutscene` design 58).
    #[uniform(107)]
    pub sky: [Vec4; 18],
    #[uniform(108)]
    pub light: Vec4,
}

impl Default for FarBody {
    fn default() -> Self {
        Self {
            look: Vec4::new(0.0, 1.0, 0.0, 0.0),
            clouds: Vec4::ZERO,
            cloud_map: None,
            city: Vec4::ZERO,
            fog: Vec4::ZERO,
            fog_colour: Vec4::ZERO,
            sky: [Vec4::ZERO; 18],
            light: Vec4::ZERO,
        }
    }
}

/// Every far sphere lit by the sky's light as the terrain is
/// (`intro-cutscene` design 58): the live world's sky fill by the sun's
/// height and the weather's cloud terms, set when they move.
pub fn light_far_bodies(
    weather: Res<pbd_app::config::WeatherSettings>,
    mut materials: ResMut<Assets<FarBodyMaterial>>,
    mut last: Local<Option<([Vec4; 18], Vec4)>>,
) {
    let sky = pbd_app::planet::far_sky_fill();
    // z two under `PBD_HANDOVER_OLD`: lit by its star alone, as before.
    let set = if pbd_app::sky::handover_old() {
        2.0
    } else {
        1.0
    };
    let light = Vec4::new(weather.cloud_shadow, weather.overcast_amb_dim, set, 0.0);
    let changed = *last != Some((sky, light));
    *last = Some((sky, light));
    let ids: Vec<_> = materials.iter().map(|(id, _)| id).collect();
    for id in ids {
        let stale = materials
            .get(id)
            .is_some_and(|m| changed || m.extension.light.z < 0.5);
        if stale && let Some(m) = materials.get_mut(id) {
            m.extension.sky = sky;
            m.extension.light = light;
        }
    }
}

impl MaterialExtension for FarBody {
    fn fragment_shader() -> ShaderRef {
        "shaders/far_body.wgsl".into()
    }
}

/// The material a far world is drawn in.
pub type FarBodyMaterial = ExtendedMaterial<StandardMaterial, FarBody>;

/// A far world's material from the standard one it had: its glow kept, its
/// map to come from its bake.
pub fn far_body(base: &StandardMaterial) -> FarBodyMaterial {
    FarBodyMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: None,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..base.clone()
        },
        extension: FarBody::default(),
    }
}

/// The far maps baked and being baked, by generator, and the materials
/// that wait for them.
/// A bake under way: the map and the seconds it took, or why it failed.
type Baking = Task<Result<(Vec<u8>, Option<Vec<u8>>, f64), String>>;

#[derive(Resource, Default)]
pub struct BodyAlbedos {
    ready: BTreeMap<u32, Handle<Image>>,
    /// An ecumenopolis's night map (design 52), by generator.
    nights: BTreeMap<u32, Handle<Image>>,
    baking: BTreeMap<u32, Baking>,
    waiting: Vec<(u32, AssetId<FarBodyMaterial>)>,
    /// Every material that wears a generator's map, and the generator.
    worn: Vec<(u32, AssetId<FarBodyMaterial>)>,
}

impl BodyAlbedos {
    /// Bake `generator`'s map if it is not baked or baking.
    pub fn want(&mut self, generator: u32) {
        if self.ready.contains_key(&generator) || self.baking.contains_key(&generator) {
            return;
        }
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let started = std::time::Instant::now();
            bake(generator, WIDTH, HEIGHT).map(|m| {
                let night = bake_night(generator, WIDTH, HEIGHT);
                (m, night, started.elapsed().as_secs_f64())
            })
        });
        self.baking.insert(generator, task);
    }

    /// Give `material` `generator`'s map as its albedo once it is baked
    /// (at once if it is).
    pub fn wear(&mut self, generator: u32, material: AssetId<FarBodyMaterial>) {
        self.want(generator);
        self.waiting.push((generator, material));
        self.worn.push((generator, material));
    }

    /// Every material that wears a generator's map, and the generator.
    pub fn worn(&self) -> &[(u32, AssetId<FarBodyMaterial>)] {
        &self.worn
    }

    /// A generator's map, if it is baked.
    pub fn get(&self, generator: u32) -> Option<&Handle<Image>> {
        self.ready.get(&generator)
    }
}

/// Take in what has been baked, and dress the materials waiting for it.
pub fn take_bakes(
    albedos: Option<ResMut<BodyAlbedos>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FarBodyMaterial>>,
) {
    let Some(mut albedos) = albedos else {
        return;
    };
    let albedos = &mut *albedos;
    let done: Vec<u32> = albedos
        .baking
        .iter_mut()
        .filter_map(|(g, task)| task.is_finished().then_some(*g))
        .collect();
    for generator in done {
        let Some(task) = albedos.baking.remove(&generator) else {
            continue;
        };
        match block_on(future::poll_once(task)) {
            Some(Ok((map, night, secs))) => {
                if let Some(night) = night {
                    let night = images.add(image(&night, WIDTH, HEIGHT));
                    albedos.nights.insert(generator, night);
                }
                let image = image(&map, WIDTH, HEIGHT);
                let bytes = image.data.as_ref().map_or(0, Vec::len);
                info!(
                    "BODY_ALBEDO generator {generator}: {WIDTH} x {HEIGHT} baked in {:.0} ms, {:.2} MB with its mips",
                    secs * 1000.0,
                    bytes as f64 / (1024.0 * 1024.0)
                );
                albedos.ready.insert(generator, images.add(image));
            }
            Some(Err(e)) => warn!("BODY_ALBEDO generator {generator}: {e}"),
            None => {}
        }
    }
    albedos.waiting.retain(|(generator, id)| {
        let Some(map) = albedos.ready.get(generator) else {
            return true;
        };
        if let Some(m) = materials.get_mut(*id) {
            m.base.base_color_texture = Some(map.clone());
            // its night side's lights (design 52), none on a world without
            m.base.emissive_texture = albedos.nights.get(generator).cloned();
            m.base.emissive = if m.base.emissive_texture.is_some() {
                LinearRgba::WHITE
            } else {
                LinearRgba::BLACK
            };
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map is the world's own ground: its sea where the generator puts
    /// sea, in the world's own water, and its land in its own sheets.
    #[test]
    fn the_map_is_the_worlds_own_ground() {
        let (w, h) = (64, 32);
        let map = bake(1003, w, h).expect("Sequoia bakes");
        let cfg = TerrainConfig::for_generator(1003).unwrap();
        let src = source(1003).unwrap();
        let mut sea = 0;
        for row in 0..h {
            for col in 0..w {
                let t = pbd_core::map::base_texel(&cfg, texel_direction(col, row, w, h));
                let i = ((row * w + col) * 4) as usize;
                let px = [map[i], map[i + 1], map[i + 2]];
                if t.sea {
                    sea += 1;
                    let deep = src.deep.map(|c| to_srgb(c).round() as u8);
                    let shallow = src.shallow.map(|c| to_srgb(c).round() as u8);
                    for c in 0..3 {
                        let (lo, hi) = (deep[c].min(shallow[c]), deep[c].max(shallow[c]));
                        assert!(px[c] >= lo.saturating_sub(1) && px[c] <= hi + 1, "{px:?}");
                    }
                }
            }
        }
        assert!(sea > 0 && sea < w * h, "Sequoia has land and sea");
        // Sequoia's deep sea is near black-green (its `deep_color`), not
        // the mint (42, 102, 85) the old hand-drawn map gave it
        let deep = src.deep.map(|c| to_srgb(c).round() as u8);
        assert!(deep[1] < 60, "{deep:?}");
    }

    /// Design 54: Solaria v4's far map wears its meadows' shade on its green
    /// tops, as the terrain draws them near, and nothing else of v3's map
    /// moves (its sea, its stone, its sand).
    #[test]
    fn solaria_v4_far_map_wears_its_meadows() {
        let (w, h) = (96, 48);
        let (v3, v4) = (bake(3003, w, h).unwrap(), bake(3004, w, h).unwrap());
        let cfg = TerrainConfig::for_generator(3004).unwrap();
        let (mut green, mut moved) = (0, 0);
        let mut hues = Vec::new();
        for row in 0..h {
            for col in 0..w {
                let t = pbd_core::map::base_texel(&cfg, texel_direction(col, row, w, h));
                let i = ((row * w + col) * 4) as usize;
                let is_green = !t.sea
                    && matches!(
                        t.top,
                        pbd_core::terrain::Material::Grass
                            | pbd_core::terrain::Material::DryGrass
                            | pbd_core::terrain::Material::JungleGrass
                    )
                    && pbd_core::meadows::biome_wet(t.biome).is_some();
                if is_green {
                    green += 1;
                    moved += usize::from(v3[i..i + 3] != v4[i..i + 3]);
                    let [r, g, b] = [v4[i], v4[i + 1], v4[i + 2]].map(f32::from);
                    hues.push((g - r) / (g - b).max(1.0));
                } else {
                    assert_eq!(v3[i..i + 3], v4[i..i + 3], "texel {col},{row}");
                }
            }
        }
        assert!(green > 200 && moved * 10 > green * 9, "{moved} of {green}");
        hues.sort_by(f32::total_cmp);
        let spread = hues[hues.len() * 9 / 10] - hues[hues.len() / 10];
        assert!(spread > 0.15, "the greens spread: {spread}");
    }

    /// A far world is lit with the terrain's own numbers (`far_body.wgsl`),
    /// and masked by the terrain's own screen-door.
    #[test]
    fn a_far_world_is_lit_as_the_terrain_is() {
        let shader = include_str!("../../../../assets/shaders/far_body.wgsl").replace("\r\n", "\n");
        let [r, g, b] = pbd_core::sky_light::SUN_NOW;
        assert!(shader.contains(&format!(
            "const SUN_NOW = vec3<f32>({r:.2}, {g:.2}, {b:.2});"
        )));
        let [r, g, b] = pbd_core::sky_light::AMBIENT_FLOOR;
        assert!(shader.contains(&format!(
            "const AMBIENT_FLOOR = vec3<f32>({r:.3}, {g:.3}, {b:.3});"
        )));
        let terrain =
            include_str!("../../../../assets/shaders/field_lit.wgsl").replace("\r\n", "\n");
        let body = |s: &str| {
            let i = s.find("fn bayer4").expect("a bayer4");
            let j = s[i..].find("\n}\n").expect("its end");
            s[i..i + j].to_string()
        };
        assert_eq!(body(&shader), body(&terrain));
        assert!(shader.contains("if bayer4(in.position.xy) < look.x {"));
    }

    /// Design 52: a city world's night map is its own ground's: the sea
    /// dark but for its boats' lights, the city in its districts' light;
    /// no other world has one.
    #[test]
    fn the_night_map_is_the_worlds_own_ground() {
        assert!(bake_night(1003, 8, 4).is_none(), "Sequoia has no city");
        let (w, h) = (64, 32);
        let night = bake_night(4005, w, h).expect("Metropoline v5 burns");
        let cfg = TerrainConfig::for_generator(4005).unwrap();
        let (mut sea, mut land) = (Vec::new(), Vec::new());
        for row in 0..h {
            for col in 0..w {
                let d = texel_direction(col, row, w, h);
                let i = ((row * w + col) * 4) as usize;
                let px = [night[i], night[i + 1], night[i + 2]];
                let want = pbd_app::ecumenopolis::far_night(&cfg, d)
                    .map(|v| to_srgb(v).round().clamp(0.0, 255.0) as u8);
                assert_eq!(px, want);
                if pbd_core::planet_gen::surface_altitude(&cfg, d) < cfg.sea_level_m {
                    sea.push(px);
                } else {
                    land.push(px);
                }
            }
        }
        let mean = |v: &[[u8; 3]]| {
            v.iter()
                .map(|p| p.iter().map(|&c| c as f32).sum::<f32>())
                .sum::<f32>()
                / v.len() as f32
        };
        assert!(!sea.is_empty() && !land.is_empty());
        assert!(
            mean(&sea) > 0.0 && mean(&sea) < 0.6 * mean(&land),
            "{} {}",
            mean(&sea),
            mean(&land)
        );
        // the districts differ in colour: more than one hue over the land
        let hues: std::collections::BTreeSet<_> = land
            .iter()
            .filter(|p| p.iter().any(|&c| c > 0))
            .map(|p| (p[2] as i32 * 4 / (p[0] as i32 + 1)).min(8))
            .collect();
        assert!(hues.len() >= 3, "{hues:?}");
    }

    /// Design 52 round 2: the far sphere wears the world's own fog as the
    /// live planet's water pass draws it, so the hand-over does not change
    /// it: the same layer (its extinction times its fall-off, through the
    /// view's slant), the same colour by day and the same city glow by night.
    #[test]
    fn the_far_sphere_wears_the_live_fog() {
        let far = include_str!("../../../../assets/shaders/far_body.wgsl").replace("\r\n", "\n");
        let water = include_str!("../../../../assets/shaders/water.wgsl").replace("\r\n", "\n");
        let city = |s: &str| {
            let i = s
                .find("const WORLD_FOG_CITY: f32 = ")
                .expect("the city's share");
            s[i..i + s[i..].find(';').unwrap()].to_string()
        };
        assert_eq!(city(&far), city(&water));
        assert!(far.contains("let kept = exp(-fog.x*fog.y/slant);"));
        assert!(far.contains(
            "let tint = fog_colour.rgb*mix(0.06, 1.0, day) + city.rgb*WORLD_FOG_CITY*(1.0 - day);"
        ));
        assert!(water.contains("let tint = view.world_fog.rgb*mix(0.06, 1.0, day)"));
        assert!(water.contains("+ view.city_air.rgb*WORLD_FOG_CITY*(1.0 - day);"));
        assert!(water.contains("if (view.height_fog.w > 0.5) { return world_fog(uv, color); }"));
    }

    /// Where Bevy's sphere puts a texel: its north pole up, its seam at +X.
    #[test]
    fn the_map_is_laid_as_the_sphere_lays_it() {
        assert!(texel_direction(0, 0, 64, 32).y > 0.99);
        assert!(texel_direction(0, 31, 64, 32).y < -0.99);
        let seam = texel_direction(0, 16, 1024, 32);
        assert!(seam.x > 0.99, "{seam}");
    }

    /// `intro-cutscene` design 58: the far sphere's sun after its air and
    /// its sky's light are the terrain's, line for line, and the sky's light
    /// is the planet's table (`far_sky_fill`) at its sun heights.
    #[test]
    fn a_far_world_takes_the_terrains_sun_and_sky() {
        let far = include_str!("../../../../assets/shaders/far_body.wgsl");
        let terrain = include_str!("../../../../assets/shaders/planet_surface.wgsl");
        for line in [
            "const SKY_TAU = vec3<f32>(0.040, 0.100, 0.240);",
            "const SKY_TAU_M = 0.07;",
            "const SUN_NORM = vec3<f32>(0.880787, 0.821865, 0.699257);",
            "    return 1.0/(sin(h) + 0.50572*pow(h*57.29578 + 6.07995, -1.6364));",
            "    let t = exp(-(SKY_TAU + SKY_TAU_M)*airmass(e));",
        ] {
            assert!(far.contains(line) && terrain.contains(line), "{line}");
        }
        let (lo, hi) = pbd_app::planet::FAR_SKY_E;
        assert!(far.contains(&format!("const FAR_SKY_E = vec2<f32>({lo:?}, {hi:?});")));
        assert!(far.contains("var colour = albedo * (sun + fill + AMBIENT_FLOOR)"));
        let table = pbd_app::planet::far_sky_fill();
        for k in 0..9 {
            let e = lo + (hi - lo) * k as f32 / 8.0;
            assert!((table[k].w - e).abs() < 1e-5 && (table[9 + k].w - e).abs() < 1e-5);
            assert!(table[k].truncate().min_element() >= 0.0);
        }
        // Day is brighter than dusk, under a clear sky as under the deck.
        assert!(table[8].truncate().length() > table[2].truncate().length());
        assert!(table[17].truncate().length() > table[11].truncate().length());
    }
}
