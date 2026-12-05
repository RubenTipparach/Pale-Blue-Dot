//! Where each crop can grow, as a picture of the planet (`plant-guide`
//! design P3): the field guide's Plants thumbnail and the map's plant overlay
//! draw the same mask.
//!
//! The map's base texels are pooled once per world into a ground raster of
//! places, `None` on the sea and on a top that does not till, and a crop's
//! mask marks the pixels where `Crop::grows_at` holds, the rule planting
//! checks (`crop-climate`). Nothing here moves with the weather, so the masks are made once,
//! as soon as the ground lands, and kept until the generator changes.

use super::fish_map::POOL;
use super::guide::{Book, GuidePage};
use super::map_screen::{MapChoice, MapOverlay, MapRaster};
use super::menu::Screen;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_app::world_map::{BASE, level_size};
use pbd_core::farming::{Climate, Crop, Place, tillable};
use pbd_core::map::Texel;
use pbd_core::regrow::{Ground, Plant};
use pbd_core::terrain::Material;

/// A marked pixel: ground where the crop grows.
pub const PLANT_MARK: [u8; 4] = [128, 214, 92, 235];

/// The planet's ground, pooled from the base: each pixel's place where a
/// crop could be sown, `None` on the sea or where the top does not till.
#[derive(Clone, Debug)]
pub struct PlantGround {
    pub width: usize,
    pub height: usize,
    pub places: Vec<Option<Place>>,
    /// Each pixel's climate off the sea, whatever its top, and its top: the
    /// regrown plants' masks (`regrow-everything` design 10).
    pub tops: Vec<(Option<Climate>, Material)>,
}

/// What one base texel offers a crop: its place (its biome's climate and
/// `band`, its band's), where it tills.
pub fn ground_of(texel: &Texel, band: Option<Climate>) -> Option<Place> {
    if texel.sea || !tillable(texel.top) {
        return None;
    }
    Some(Place {
        biome: Climate::of(texel.biome),
        band,
    })
}

/// Pool the base's texels (`width` across) into the ground raster, each
/// block taking its centre texel. `band` is the band's climate at a pixel's
/// direction and altitude (`Climate::band` on the world's terrain).
pub fn pool_ground(
    base: &[Texel],
    width: usize,
    band: impl Fn(Vec3, f32) -> Option<Climate>,
) -> PlantGround {
    let height = base.len() / width.max(1);
    let (w, h) = (width / POOL, height / POOL);
    let mut places = Vec::with_capacity(w * h);
    let mut tops = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (cx, cy) = (x * POOL + POOL / 2, y * POOL + POOL / 2);
            let centre = &base[cy * width + cx];
            let d = pbd_core::geo::pixel_direction(cx, cy, width, height);
            places.push(ground_of(centre, band(d, centre.altitude_m)));
            tops.push(if centre.sea {
                (None, Material::Water)
            } else {
                (Climate::of(centre.biome), centre.top)
            });
        }
    }
    PlantGround {
        width: w,
        height: h,
        places,
        tops,
    }
}

/// A regrown plant's mask: where its climate and its ground are. Grass,
/// sown on bare dirt, is marked wherever earth is (dug grass leaves dirt).
pub fn plant_mask(ground: &PlantGround, plant: Plant) -> Vec<u8> {
    let takes = |m: Material| match plant.row().ground {
        Ground::Bare => Ground::Earth.takes(m),
        g => g.takes(m),
    };
    ground
        .tops
        .iter()
        .flat_map(|&(c, m)| {
            if plant.grows_in(c) && takes(m) {
                PLANT_MARK
            } else {
                [0; 4]
            }
        })
        .collect()
}

/// A crop's mask, RGBA row by row: [`PLANT_MARK`] where it grows, clear
/// elsewhere.
pub fn mask(ground: &PlantGround, crop: Crop) -> Vec<u8> {
    ground
        .places
        .iter()
        .flat_map(|p| {
            if p.is_some_and(|p| crop.grows_at(p)) {
                PLANT_MARK
            } else {
                [0; 4]
            }
        })
        .collect()
}

/// The ground and the crops' masks, built once per world.
#[derive(Resource, Default)]
pub struct PlantMaps {
    task: Option<Task<PlantGround>>,
    /// The generator the masks were made for.
    generator: Option<u32>,
    /// By crop index, then the regrown plants after the crops.
    pub masks: Vec<Handle<Image>>,
}

impl PlantMaps {
    /// The crop's mask as built, if it is.
    pub fn mask(&self, crop: u8) -> Option<Handle<Image>> {
        self.masks.get(crop as usize).cloned()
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

/// Whether a plant mask is wanted now: the guide's Plants tab, or the map's
/// plant overlay.
pub fn wanted(screen: Screen, page: &GuidePage, choice: &MapChoice) -> bool {
    match (screen, choice.overlay) {
        (Screen::Guide, _) => page.book == Book::Plants,
        (Screen::Map, MapOverlay::Plant(_)) => true,
        _ => false,
    }
}

/// Keep the crops' masks built while the guide or the map wants one.
pub fn keep(
    screen: Res<Screen>,
    page: Option<Res<GuidePage>>,
    choice: Res<MapChoice>,
    raster: Res<MapRaster>,
    mut maps: ResMut<PlantMaps>,
    mut images: ResMut<Assets<Image>>,
) {
    let generator = pbd_app::planet::generator_version();
    if maps.generator.is_some_and(|g| g != generator) {
        // Another world: its ground is another.
        for old in std::mem::take(&mut maps.masks) {
            images.remove(&old);
        }
        maps.generator = None;
        maps.task = None;
    }
    let page = page.as_deref().copied().unwrap_or_default();
    if !wanted(*screen, &page, &choice) || maps.generator.is_some() {
        return;
    }
    if let Some(task) = maps.task.as_mut() {
        if let Some(ground) = block_on(future::poll_once(task)) {
            maps.task = None;
            maps.masks = Crop::all()
                .map(|crop| mask(&ground, crop))
                .chain(Plant::all().map(|plant| plant_mask(&ground, plant)))
                .map(|rgba| images.add(mask_image(ground.width, ground.height, rgba)))
                .collect();
            maps.generator = Some(generator);
        }
    } else if let Some(texels) = raster.base_texels() {
        let (width, _) = level_size(BASE);
        let cfg = pbd_app::planet::terrain_config();
        maps.task =
            Some(AsyncComputeTaskPool::get().spawn(async move {
                pool_ground(&texels, width, |d, h| Climate::band(cfg, d, h))
            }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::planet_gen::Biome;

    fn texel(biome: Biome, top: Material, sea: bool) -> Texel {
        Texel {
            altitude_m: 5.0,
            biome,
            top,
            sea,
            place: None,
            river: 0,
        }
    }

    /// Every pixel of every crop's mask is `Crop::grows_in` on the pixel's
    /// climate, and the sea and a top that does not till are never marked
    /// (`plant-guide` 2.1).
    #[test]
    fn the_mask_agrees_with_grows_in_and_skips_sea_and_rock() {
        let biomes = [
            Biome::Fields,
            Biome::Desert,
            Biome::Tundra,
            Biome::Jungle,
            Biome::Mountains,
            Biome::Ocean,
        ];
        let tops = [
            Material::Grass,
            Material::DesertSand,
            Material::Dirt,
            Material::Stone,
        ];
        let width = POOL * biomes.len();
        let height = POOL * tops.len() * 2;
        let mut base = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let row = y / POOL;
                base.push(texel(
                    biomes[x / POOL],
                    tops[row % tops.len()],
                    row >= tops.len(),
                ));
            }
        }
        // A band that is the biome's own: the guide's old reading.
        let ground = pool_ground(&base, width, |_, _| None);
        assert_eq!(ground.width, biomes.len());
        assert_eq!(ground.height, tops.len() * 2);
        let mut any = false;
        for crop in Crop::all() {
            let rgba = mask(&ground, crop);
            assert_eq!(rgba.len(), ground.places.len() * 4);
            for (i, place) in ground.places.iter().enumerate() {
                let (x, y) = (i % ground.width, i / ground.width);
                let t = texel(biomes[x], tops[y % tops.len()], y >= tops.len());
                let got = rgba[i * 4 + 3] != 0;
                assert_eq!(
                    got,
                    place.is_some_and(|p| crop.grows_at(p)),
                    "{} at {i}",
                    crop.row().code
                );
                assert_eq!(*place, ground_of(&t, None));
                if t.sea || !tillable(t.top) {
                    assert!(!got, "{} marked on sea or rock", crop.row().code);
                }
                any |= got;
            }
        }
        assert!(any, "some crop grows somewhere");
    }

    /// Chili is marked on the desert's sand and wheat is not.
    #[test]
    fn chili_grows_in_the_desert_and_wheat_does_not() {
        let sand = PlantGround {
            width: 1,
            height: 1,
            places: vec![ground_of(
                &texel(Biome::Desert, Material::DesertSand, false),
                Some(Climate::Hot),
            )],
            tops: vec![],
        };
        assert_ne!(mask(&sand, Crop::CHILI)[3], 0);
        assert_eq!(mask(&sand, Crop::WHEAT)[3], 0);
    }

    /// A swamp in the jungle's band (`crop-climate`): chili and wheat are
    /// both marked, as the planting check sows both there; a swamp in the
    /// temperate band marks wheat and not chili.
    #[test]
    fn a_jungle_swamp_is_marked_for_chili() {
        let swamp = texel(Biome::Swamp, Material::Grass, false);
        let base = vec![swamp; POOL * POOL * 2];
        // Two pooled pixels stacked: the upper in the jungle's band.
        let ground = pool_ground(&base, POOL, |d, _| {
            Some(if d.y > 0.0 {
                Climate::Hot
            } else {
                Climate::Temperate
            })
        });
        let (chili, wheat) = (mask(&ground, Crop::CHILI), mask(&ground, Crop::WHEAT));
        assert_ne!(chili[3], 0, "chili on the jungle's swamp");
        assert_eq!(chili[7], 0, "no chili on the temperate swamp");
        assert_ne!(wheat[3], 0);
        assert_ne!(wheat[7], 0);
    }

    /// A cactus is marked on the desert's sand and not on fields' grass; an
    /// oak the other way round (`regrow-everything` 3.3).
    #[test]
    fn regrown_plants_are_marked_by_climate_and_ground() {
        let base = vec![texel(Biome::Desert, Material::DesertSand, false); POOL * POOL]
            .into_iter()
            .chain(vec![
                texel(Biome::Fields, Material::Grass, false);
                POOL * POOL
            ])
            .collect::<Vec<_>>();
        // Two pooled pixels stacked: desert above fields.
        let ground = pool_ground(&base, POOL, |_, _| None);
        let cactus = Plant::of_good(pbd_core::goods::Good::CACTUS_CUTTING).unwrap();
        let oak = Plant::of_good(pbd_core::goods::Good::OAK_SAPLING).unwrap();
        let (c, o) = (plant_mask(&ground, cactus), plant_mask(&ground, oak));
        assert_ne!(c[3], 0);
        assert_eq!(c[7], 0);
        assert_eq!(o[3], 0);
        assert_ne!(o[7], 0);
    }
}
