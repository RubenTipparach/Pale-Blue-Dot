//! Where each species can spawn now, as a picture of the planet
//! (`climate-and-fish-maps` design F2): the field guide's range thumbnail
//! and the map's fish overlay draw the same mask.
//!
//! The map's base texels are pooled into a smaller water raster once per
//! world, and a species' mask is that raster with the live temperature put
//! through `Species::can_spawn`, the rule the spawner itself decides by.
//! Both are built on the pool and kept; a mask is rebuilt when the
//! atmosphere has moved on, and the old one shows until the new one lands.

use super::guide::{Book, GuidePage};
use super::map_screen::{MapChoice, MapOverlay, MapRaster};
use super::menu::Screen;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_app::atmosphere::Air;
use pbd_app::config::FaunaConfig;
use pbd_app::fish::Body;
use pbd_app::planet::terrain_config;
use pbd_app::world_map::{BASE, level_size};
use pbd_core::fauna::{Environment, Species, WaterClass, WaterLimits, sea_class};
use pbd_core::map::Texel;
use pbd_core::planet_gen::TerrainConfig;
use std::collections::HashMap;
use std::sync::Arc;

/// How many base pixels a side of one water pixel pools.
pub const POOL: usize = 4;

/// A marked pixel: water where a school of the species can spawn now.
pub const MARK: [u8; 4] = [255, 196, 70, 235];

/// The direction at the centre of pixel `(x, y)` of a `w x h` map, as the
/// base's rows run: row 0 at `v = 0`.
pub fn pixel_direction(x: usize, y: usize, w: usize, h: usize) -> Vec3 {
    pbd_core::geo::unproject(Vec2::new(
        (x as f32 + 0.5) / w as f32,
        (y as f32 + 0.5) / h as f32,
    ))
}

/// One water pixel: what the spawner's rule reads of a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterTexel {
    pub class: WaterClass,
    pub depth_m: f32,
    pub place: Option<Environment>,
}

/// The planet's water, pooled from the base: `None` where it is dry.
#[derive(Clone, Debug)]
pub struct FishWater {
    pub width: usize,
    pub height: usize,
    pub texels: Vec<Option<WaterTexel>>,
}

/// Pool the base's texels (`width` across) into the water raster. A block
/// with any river texel is river, at the reach's depth there, so a thin
/// river survives; otherwise its centre texel says sea or land, the sea
/// classed by depth as `fauna::water_class` classes it.
pub fn pool_water(
    cfg: &TerrainConfig,
    base: &[Texel],
    width: usize,
    limits: &WaterLimits,
) -> FishWater {
    let height = base.len() / width.max(1);
    let (w, h) = (width / POOL, height / POOL);
    let mut texels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let at = |dx: usize, dy: usize| (y * POOL + dy) * width + x * POOL + dx;
            let river = (0..POOL * POOL)
                .map(|k| (k % POOL, k / POOL))
                .find(|&(dx, dy)| base[at(dx, dy)].river > 0)
                .and_then(|(dx, dy)| {
                    let t = &base[at(dx, dy)];
                    let d = pixel_direction(x * POOL + dx, y * POOL + dy, width, height);
                    let top = pbd_core::rivers::at(cfg, d)?.level as f32;
                    Some(WaterTexel {
                        class: WaterClass::River,
                        depth_m: top - t.altitude_m,
                        place: t.place,
                    })
                });
            let centre = &base[at(POOL / 2, POOL / 2)];
            texels.push(river.or_else(|| {
                centre.sea.then(|| {
                    let depth_m = cfg.sea_level_m - centre.altitude_m;
                    WaterTexel {
                        class: sea_class(depth_m, limits),
                        depth_m,
                        place: centre.place,
                    }
                })
            }));
        }
    }
    FishWater {
        width: w,
        height: h,
        texels,
    }
}

/// Whether a school of `species` can spawn at water pixel `i` now, by the
/// spawner's own rule at the temperature there.
pub fn marked(
    water: &FishWater,
    i: usize,
    species: &Species,
    limits: &WaterLimits,
    temperature: &impl Fn(Vec3) -> f32,
) -> bool {
    water.texels[i].is_some_and(|t| {
        let d = pixel_direction(i % water.width, i / water.width, water.width, water.height);
        species.can_spawn(t.class, temperature(d), t.depth_m, t.place, limits)
    })
}

/// A species' mask, RGBA row by row: [`MARK`] where it can spawn, clear
/// elsewhere.
pub fn mask(
    water: &FishWater,
    species: &Species,
    limits: &WaterLimits,
    temperature: impl Fn(Vec3) -> f32,
) -> Vec<u8> {
    (0..water.texels.len())
        .flat_map(|i| {
            if marked(water, i, species, limits, &temperature) {
                MARK
            } else {
                [0; 4]
            }
        })
        .collect()
}

type MaskJob = Task<(u64, Vec<u8>)>;

/// The water raster and the masks built from it.
#[derive(Resource, Default)]
pub struct FishMaps {
    pub water: Option<Arc<FishWater>>,
    water_task: Option<Task<FishWater>>,
    /// Each species' mask, with the atmosphere generation it was made at.
    pub masks: HashMap<u16, (u64, Handle<Image>)>,
    tasks: HashMap<u16, MaskJob>,
}

impl FishMaps {
    /// The species' mask as built, if it is.
    pub fn mask(&self, species: u16) -> Option<Handle<Image>> {
        self.masks.get(&species).map(|(_, h)| h.clone())
    }
}

fn mask_image(width: usize, height: usize, rgba: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// The species wanted now: the guide's page on its Fish tab, or the map's
/// fish overlay.
fn wanted(screen: Screen, page: &GuidePage, choice: &MapChoice) -> Option<u16> {
    match (screen, choice.overlay) {
        (Screen::Guide, _) => (page.book == Book::Fish).then_some(page.species),
        (Screen::Map, MapOverlay::Fish(species)) => Some(species),
        _ => None,
    }
}

/// Keep the water raster and the wanted species' mask built, on the pool,
/// while the guide or the map wants one. Nothing runs otherwise.
#[allow(clippy::too_many_arguments)]
pub fn keep(
    screen: Res<Screen>,
    page: Option<Res<GuidePage>>,
    choice: Res<MapChoice>,
    raster: Res<MapRaster>,
    fauna: Option<Res<FaunaConfig>>,
    body: Option<Res<Body>>,
    air: Option<Res<Air>>,
    mut maps: ResMut<FishMaps>,
    mut images: ResMut<Assets<Image>>,
) {
    let page = page.as_deref().copied().unwrap_or_default();
    let (Some(species), Some(fauna), Some(body)) = (wanted(*screen, &page, &choice), fauna, body)
    else {
        return;
    };
    let limits = fauna.0.water;
    if maps.water.is_none() {
        if let Some(task) = maps.water_task.as_mut() {
            if let Some(water) = block_on(future::poll_once(task)) {
                maps.water_task = None;
                maps.water = Some(Arc::new(water));
            }
        } else if let Some(texels) = raster.base_texels() {
            let cfg = *terrain_config();
            let (width, _) = level_size(BASE);
            maps.water_task = Some(
                AsyncComputeTaskPool::get()
                    .spawn(async move { pool_water(&cfg, &texels, width, &limits) }),
            );
        }
    }
    if let Some(task) = maps.tasks.get_mut(&species)
        && let Some((generation, rgba)) = block_on(future::poll_once(task))
    {
        maps.tasks.remove(&species);
        if let Some(water) = &maps.water {
            let image = images.add(mask_image(water.width, water.height, rgba));
            if let Some((_, old)) = maps.masks.insert(species, (generation, image)) {
                images.remove(&old);
            }
        }
    }
    let (Some(water), Some(air)) = (maps.water.clone(), air) else {
        return;
    };
    let stale = maps
        .masks
        .get(&species)
        .is_none_or(|(g, _)| *g != air.generation);
    if !stale || maps.tasks.contains_key(&species) {
        return;
    }
    let Some(sp) = fauna.0.roster(&body.0).get(species as usize).cloned() else {
        return;
    };
    let atmosphere = air.now.clone();
    let generation = air.generation;
    let job = move || {
        (
            generation,
            mask(&water, &sp, &limits, |d| atmosphere.sample(d).temperature),
        )
    };
    maps.tasks.insert(
        species,
        AsyncComputeTaskPool::get().spawn(async move { job() }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::fauna::FaunaSettings;

    fn texel(altitude_m: f32, sea: bool, river: u8) -> Texel {
        Texel {
            altitude_m,
            biome: pbd_core::planet_gen::Biome::Fields,
            top: pbd_core::terrain::Material::Grass,
            sea,
            place: None,
            river,
        }
    }

    /// A seeded water raster: every class, dry land, and depths across the
    /// bands.
    fn seeded(limits: &WaterLimits) -> FishWater {
        let (width, height) = (64, 32);
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let texels = (0..width * height)
            .map(|_| {
                let depth_m = (next() % 4000) as f32 / 10.0;
                match next() % 5 {
                    0 => None,
                    1 => Some(WaterTexel {
                        class: WaterClass::River,
                        depth_m: depth_m.min(6.0),
                        place: None,
                    }),
                    _ => Some(WaterTexel {
                        class: sea_class(depth_m, limits),
                        depth_m,
                        place: None,
                    }),
                }
            })
            .collect();
        FishWater {
            width,
            height,
            texels,
        }
    }

    /// The temperature field the seeded test reads: warm at the equator,
    /// frozen at the poles.
    fn temperature(d: Vec3) -> f32 {
        32.0 - 40.0 * d.y.abs()
    }

    /// Every pixel of every species' mask is the spawner's `can_spawn` on
    /// that pixel's water at that pixel's temperature, and frozen water is
    /// never marked (`climate-and-fish-maps` 0.2).
    #[test]
    fn the_mask_agrees_with_can_spawn_and_marks_no_frozen_water() {
        let settings = FaunaSettings::default();
        let limits = settings.water;
        let water = seeded(&limits);
        let roster = settings.roster(pbd_core::fauna::HOME_BODY);
        assert!(!roster.is_empty());
        let mut any = false;
        for sp in roster {
            let rgba = mask(&water, sp, &limits, temperature);
            assert_eq!(rgba.len(), water.texels.len() * 4);
            for (i, t) in water.texels.iter().enumerate() {
                let d =
                    pixel_direction(i % water.width, i / water.width, water.width, water.height);
                let want = t.is_some_and(|t| {
                    sp.can_spawn(t.class, temperature(d), t.depth_m, t.place, &limits)
                });
                let got = rgba[i * 4 + 3] != 0;
                assert_eq!(got, want, "{} at pixel {i}", sp.id);
                if temperature(d) < limits.freezes_c {
                    assert!(!got, "{} marked in frozen water", sp.id);
                }
                any |= got;
            }
        }
        assert!(any, "some species is marked somewhere");
    }

    /// A river texel anywhere in a block makes the block river; a block
    /// with none takes its centre's sea or land, the sea in its depth band.
    #[test]
    fn pooling_keeps_a_thin_river_and_classes_the_sea_by_depth() {
        let cfg = *terrain_config();
        let limits = WaterLimits::default();
        let width = POOL * 2;
        let mut base = vec![texel(5.0, false, 0); width * POOL];
        // The second block is sea, deep.
        for y in 0..POOL {
            for x in POOL..2 * POOL {
                base[y * width + x] = texel(cfg.sea_level_m - 300.0, true, 0);
            }
        }
        let water = pool_water(&cfg, &base, width, &limits);
        assert_eq!((water.width, water.height), (2, 1));
        assert_eq!(water.texels[0], None, "dry land");
        let sea = water.texels[1].expect("sea");
        assert_eq!(sea.class, sea_class(300.0, &limits));
        assert!((sea.depth_m - 300.0).abs() < 1e-3);
    }
}
