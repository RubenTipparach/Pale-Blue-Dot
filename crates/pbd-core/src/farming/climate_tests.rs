//! `crop-climate`: one rule for where a crop grows, on the generators' own
//! ground. The planting check, the seed finds and the wild plants agree at
//! every place, on every version a save can name.

use super::accept::{Refused, plant};
use super::{Climate, Crop, FarmSettings, Place, seed_turned_up, sprouts_seed};
use crate::geo::{LatLon, direction};
use crate::goods::Good;
use crate::inventory::{Item, Slots};
use crate::planet_gen::{Biome, TerrainConfig, biome_at, surface_altitude, top_material, worlds};
use crate::terrain::Material;
use glam::Vec3;

/// A grassy (or desert sand) top: its cell's key, its place by the rule the
/// game reads (the layer's height plus one, as the server and the app ask),
/// its biome and its top.
#[derive(Clone)]
struct Cell {
    key: u32,
    place: Place,
    biome: Biome,
    top: Material,
}

fn cell_at(cfg: &TerrainConfig, d: Vec3) -> Option<Cell> {
    let key = crate::cell_key::key(crate::cell_key::nearest(d, cfg.finest_level))?;
    let d = crate::cell_key::key_direction(key)?;
    let surface = surface_altitude(cfg, d);
    let layer = crate::column::layer_at(surface)?;
    let height = crate::column::layer_altitude(layer) + 1.0;
    Some(Cell {
        key,
        place: Place::at(cfg, d, height),
        biome: biome_at(cfg, d, height),
        top: top_material(cfg, d, surface),
    })
}

/// `n` directions spread evenly over the sphere (a Fibonacci lattice).
fn sphere(n: u32) -> impl Iterator<Item = Vec3> {
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let t = i as f32 * 2.399_963;
        Vec3::new(r * t.cos(), y, r * t.sin())
    })
}

/// The cells round `centre` within `reach_m`, each once.
fn around(cfg: &TerrainConfig, centre: Vec3, reach_m: f32) -> Vec<Cell> {
    let (north, east) = crate::geo::north_east(centre);
    let step = cfg.cell_width_m() * 0.5;
    let n = (reach_m / step) as i32;
    let mut keys = std::collections::BTreeSet::new();
    let mut cells = Vec::new();
    for a in -n..=n {
        for b in -n..=n {
            let off = (north * a as f32 + east * b as f32) * step / cfg.radius_m;
            if let Some(cell) = cell_at(cfg, (centre + off).normalize())
                && keys.insert(cell.key)
            {
                cells.push(cell);
            }
        }
    }
    cells
}

fn sow(crop: Crop, place: Place) -> Result<(), Refused> {
    let mut slots = Slots::new();
    slots.give(Item::Good(crop.row().seed), 1);
    plant(
        Material::Tilled,
        Material::Air,
        false,
        place,
        &slots,
        0,
        7,
        0.0,
    )
    .map(|_| ())
}

/// What a scan of cells finds of a crop: the cells that turn up its seed
/// when tilled, and those growing it wild (world seed 12345).
fn finds(cells: &[Cell], crop: Crop) -> (usize, usize) {
    let farm = FarmSettings::default();
    let seeds = cells
        .iter()
        .filter(|c| sprouts_seed(c.top))
        .filter(|c| seed_turned_up(c.key, c.place) == Some(crop.row().seed))
        .count();
    let wild = cells
        .iter()
        .filter(|c| sprouts_seed(c.top))
        .filter(|c| farm.wild_crop(12345, c.key, c.place.biome) == Some(crop))
        .count();
    (seeds, wild)
}

/// The owner's plot (2026-12-05, 13.910 7.611, "Needs a hot climate" by
/// Huatzico): version 17's swamp laid over the jungle's wet band. It is
/// temperate by its biome and hot by its band, so chili plants there, as it
/// grows wild and turns up in the jungle cells round it.
#[test]
fn the_owners_jungle_swamp_grows_chili() {
    let cfg = TerrainConfig::for_generator(17).unwrap();
    let spot = direction(LatLon {
        lat: 13.910f32.to_radians(),
        lon: 7.611f32.to_radians(),
    });
    let here = cell_at(&cfg, spot).unwrap();
    assert_eq!(here.biome, Biome::Swamp);
    assert_eq!(here.place.biome, Some(Climate::Temperate));
    assert_eq!(here.place.band, Some(Climate::Hot));
    assert_eq!(sow(Crop::CHILI, here.place), Ok(()));
    // Wheat still grows there too: the swamp's own climate.
    assert_eq!(sow(Crop::WHEAT, here.place), Ok(()));
    // Round it the jungle's cells turn up chili and grow it wild, and
    // every cell within 30 m takes chili.
    let near = around(&cfg, spot, 30.0);
    let (seeds, _) = finds(&near, Crop::CHILI);
    assert!(seeds > 0, "chili seed is found round the owner's plot");
    for c in near.iter().filter(|c| c.place.biome.is_some()) {
        assert!(
            Crop::CHILI.grows_at(c.place),
            "cell {} {:?}",
            c.key,
            c.biome
        );
    }
}

/// Where the rule calls it too cold for chili (temperate fields, the
/// tundra), no cell turns up chili seed, none grows it wild, and planting it
/// is refused; in the jungle chili seed and wild chili are found, and it
/// plants there and in the desert. (The desert's generated top is sand,
/// which turns up no seed: `sand-tiles` design 5 keeps the column's sand.)
#[test]
fn chili_is_found_only_where_it_plants() {
    let cfg = TerrainConfig::for_generator(17).unwrap();
    let cells: Vec<Cell> = sphere(60_000).filter_map(|d| cell_at(&cfg, d)).collect();
    let of = |want: &[Biome]| -> Vec<&Cell> {
        cells
            .iter()
            .filter(|c| want.contains(&c.biome) && c.place.biome == c.place.band)
            .collect()
    };
    for (cold, name) in [
        (of(&[Biome::Fields]), "fields"),
        (of(&[Biome::Tundra]), "tundra"),
    ] {
        assert!(cold.len() > 100, "{name}: {}", cold.len());
        let owned: Vec<Cell> = cold.iter().copied().cloned().collect();
        assert_eq!(finds(&owned, Crop::CHILI), (0, 0), "{name}");
        assert!(
            cold.iter()
                .all(|c| sow(Crop::CHILI, c.place) == Err(Refused::Climate))
        );
    }
    assert!(
        of(&[Biome::Desert])
            .iter()
            .all(|c| sow(Crop::CHILI, c.place) == Ok(()))
    );
    let jungle: Vec<Cell> = of(&[Biome::Jungle]).into_iter().cloned().collect();
    let (seeds, wild) = finds(&jungle, Crop::CHILI);
    assert!(seeds > 0 && wild > 0, "jungle: {seeds} seeds, {wild} wild");
    assert!(jungle.iter().all(|c| sow(Crop::CHILI, c.place) == Ok(())));
}

/// For every generator a save can name and every crop: each seed a grassy
/// cell turns up, and each wild plant (whose generation is pinned on the
/// biome's climate), is of a crop the planting check sows on that cell.
#[test]
fn the_finds_and_the_planting_check_agree_on_every_version() {
    let farm = FarmSettings::default();
    let versions = (0..=crate::terrain::GENERATOR_VERSION).chain(worlds::ALL);
    let mut checked = 0;
    for version in versions {
        let Some(cfg) = TerrainConfig::for_generator(version) else {
            continue;
        };
        for cell in sphere(4_000).filter_map(|d| cell_at(&cfg, d)) {
            if !sprouts_seed(cell.top) {
                continue;
            }
            let found = seed_turned_up(cell.key, cell.place).into_iter().chain(
                farm.wild_crop(version.into(), cell.key, cell.place.biome)
                    .map(|c| c.row().seed),
            );
            for seed in found {
                let crop = Crop::of_seed(seed).unwrap();
                assert_eq!(
                    sow(crop, cell.place),
                    Ok(()),
                    "version {version}: {} at cell {} ({:?})",
                    crop.row().code,
                    cell.key,
                    cell.biome
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 1000, "{checked}");
    // And the seed list a place gives is exactly the crops that plant there.
    for place in [
        Place::of_biome(Biome::Fields),
        Place {
            biome: Some(Climate::Temperate),
            band: Some(Climate::Hot),
        },
    ] {
        let given: std::collections::BTreeSet<Good> =
            (0..2000).filter_map(|c| seed_turned_up(c, place)).collect();
        let planted: std::collections::BTreeSet<Good> = Crop::all()
            .filter(|&c| sow(c, place).is_ok())
            .map(|c| c.row().seed)
            .collect();
        assert_eq!(given, planted, "{place:?}");
    }
}

/// The band follows `biome_at`'s lines without the wet lowlands: where the
/// biome is not a beach or a swamp, the two climates are the same.
#[test]
fn the_band_is_the_biome_away_from_beaches_and_swamps() {
    for version in [12, 17] {
        let cfg = TerrainConfig::for_generator(version).unwrap();
        for d in sphere(20_000) {
            let h = surface_altitude(&cfg, d);
            let biome = biome_at(&cfg, d, h);
            if !matches!(biome, Biome::Beach | Biome::Swamp) {
                assert_eq!(
                    Climate::band(&cfg, d, h),
                    Climate::of(biome),
                    "version {version} {biome:?}"
                );
            }
        }
    }
}
