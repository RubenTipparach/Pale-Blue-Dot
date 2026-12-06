//! Spherical terrain generator: Tenebris's `planet_gen.rs`, ported term for
//! term at its unit-sphere scales, with every height re-authored in metres
//! against this body's budget (`openspec/changes/tenebris-terrain`).
//!
//! The order of the altitude terms is the shape: a sharpened continent
//! field, ridged mountains multiplied by the land so they stand inland, hills,
//! detail, an ocean floor that deepens past the beach, then islands, rivers,
//! eased shorelines and rocky highlands. The biome is one classification of a
//! direction that the top block, the trees and the scatter all read.
//!
//! Directions are unit vectors on the body. Everything is `f32` in the same
//! order of operations as the reference, so a sample can be checked against
//! it bit for bit. Changing any of it changes every world: bump
//! [`crate::terrain::GENERATOR_VERSION`] with it.

use glam::Vec3;

use crate::terrain::Material;

/// Every tunable of the generator, with units. One source of defaults, so a
/// second body is a second value of this struct and never a second function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainConfig {
    /// World seed; folded into every noise field, each with its own salt.
    pub seed: u64,
    /// The body this config is authored for. A land-scale field's frequency
    /// is derived from it, so the same config on a bigger body makes MORE
    /// hills rather than bigger ones.
    pub radius_m: f32,
    /// The finest grid level the body is drawn and edited at (`intro-cutscene`
    /// design 23x): the level a player stands on, with the three under it
    /// the fine bands and the one under those the base. It does not enter
    /// the ground, which is a function of direction; it is the body's scale,
    /// carried here so it is switched with the generator. Tenebris's 11 on
    /// 4,800 m is the 2.833 m gold-standard cell.
    pub finest_level: u8,
    /// PLANET-SCALE: a unit-sphere frequency, so the feature is an ANGLE and
    /// a bigger body has the same few of them. A world has a handful of
    /// continents whatever its radius.
    pub continent_scale: f32,
    /// LAND-SCALE: the coarsest feature in METRES, so the feature is a size a
    /// player walks over. The reference's own metres, except the mountain,
    /// which is matched by SLOPE instead: fully metric it would be 120 m, and
    /// our taller ridge across a 120 m gap is a wall rather than a mountain.
    pub mountain_m: f32,
    pub hill_m: f32,
    pub detail_m: f32,
    /// Weights of the planet-scale fields in the normalised height.
    pub continent_weight: f32,
    pub mountain_height: f32,
    /// The land-scale amplitudes, in METRES rather than as a share of the
    /// relief budget, so the summit and the roughness underfoot move apart.
    pub hill_amplitude_m: f32,
    pub detail_amplitude_m: f32,
    /// Pushes the continent field toward land; the reference's 0.20 less its
    /// seeded-world trim of 0.16.
    pub land_bias: f32,
    /// Exponent on the ocean side of the normalised height: under one, the
    /// floor drops away fast past the beach.
    pub ocean_depth_power: f32,
    /// Metres one unit of normalised height is worth above the sea. The
    /// fields sum to well under one, so the summit is about half of this;
    /// the reference's 40 reaches 34 with its uplift.
    pub land_scale_m: f32,
    /// Metres one unit of normalised depth is worth below the sea; the floor
    /// reaches about a quarter of it.
    pub ocean_scale_m: f32,
    /// Sea level, metres above the base radius.
    pub sea_level_m: f32,
    /// Half-width of the sand band about the waterline, metres.
    pub beach_band_m: f32,
    /// Islands: a low-frequency field lifts land out of shallow sea.
    pub island_scale: f32,
    pub island_threshold: f32,
    pub island_height_m: f32,
    /// Rivers: a ridged iso-line pulled to a bed below the sea, on lowland only.
    pub river_m: f32,
    pub river_threshold: f32,
    pub river_depth_m: f32,
    pub river_max_elev_m: f32,
    /// Shoreline easing: within the band the slope is cut by the flatten
    /// factor at the waterline, easing back to full at the band's edge.
    pub shore_band_m: f32,
    pub shore_flatten: f32,
    /// Rocky highlands: a region field lifts whole areas above the threshold.
    /// Planet-scale: a mountain COUNTRY is a region of the world.
    pub rocky_scale: f32,
    pub rocky_above: f32,
    pub rocky_uplift_m: f32,
    /// Moisture field and the biome thresholds on it.
    pub moisture_m: f32,
    pub desert_below: f32,
    pub wet_above: f32,
    pub swamp_max_elev_m: f32,
    /// Above this the biome is Mountains; above the snowcap its top is snow.
    pub mountain_elev_m: f32,
    pub mountain_snowcap_elev_m: f32,
    /// Temperate hills: bare stone above the snow line, snow above the stone
    /// line; the cold band halves its snow line.
    pub snow_line_m: f32,
    pub stone_line_m: f32,
    /// |latitude| (as |y|) above which the surface is Tundra, and polar.
    pub cold_latitude: f32,
    pub polar_latitude: f32,
    /// Fraction of desert tops that break into rock.
    pub desert_rock_frac: f32,
    /// How a desert's rock and a swamp's water are laid out. `None` is the
    /// reference's latitude dither, which puts them in straight east-west
    /// bands (version 4). `Some(metres)` lays them by height: one band of
    /// rock every `metres`, `desert_rock_frac` of it thick, so the rock
    /// follows the contours, and a swamp's water in its lowest layer, its
    /// dirt one above (version 5, survey G1).
    pub strata_m: Option<f32>,
    /// Mountain ranges in regions of their own (`taller-mountains` decision
    /// 1). `None` has none (versions 4 and 5).
    pub ranges: Option<Ranges>,
    /// The sea's places (`ocean-environments` design B10): reefs, kelp,
    /// polar sea, vents and trenches, by `ocean::places::environment`, and
    /// the trench's carve. `None` has only the coast and the open sea
    /// (versions 4 to 6).
    pub ocean: Option<crate::ocean::places::OceanPlaces>,
    /// Rivers that step down to the sea from springs, and marsh pools held
    /// in rimmed basins (`ocean-environments` design 13). `None` has the
    /// noise channels only (versions 4 to 7).
    pub rivers: Option<crate::rivers::RiverSettings>,
    /// Where trees stand (`flora-v2` design 12.1): [`crate::flora::TreeTable::V4`]
    /// for versions 4 to 9, M13's densities from version 10.
    pub trees: crate::flora::TreeTable,
    /// What the trees and ground cover are (`intro-cutscene` design 23y):
    /// the world's flora roster, Tenebris's on every Tenebris version.
    pub flora: crate::flora_kit::FloraKit,
    /// Ore veins in the stone (`flora-v2` design 12.8): `None` for versions
    /// 4 to 9, version 10's from it.
    pub ore: Option<crate::ore::OreVeins>,
    /// Swamps on the low wet land by the sea and the rivers (`swamps`):
    /// `None` for versions 4 to 10, which keep only `swamp_max_elev_m`'s
    /// strip of the wet coast; version 11's from it.
    pub swamps: Option<Swamps>,
    /// Acacias behind a warm beach (`flora-v2` design 12.13): the dry, low
    /// cells just inland of a beach stand the beach's acacias. `None` for
    /// versions 4 to 11; version 12's from it.
    pub beach_back: Option<BeachBack>,
    /// The sea's cells (`ocean-environments` design B24): reef rock, basalt,
    /// mussel beds and sea ice, by [`crate::ocean::cells`]. `None` for
    /// versions 4 to 12, whose sea floor is sand and stone and whose floes
    /// are pieces; version 14's from it.
    pub sea_cells: Option<crate::ocean::cells::SeaCells>,
    /// The mountain ground (`mountain-ground`, [`crate::mountain`]): flats
    /// grassed or snowed under a ragged, lowered snow line, crests scoured
    /// bare, and a tree line. `None` for versions 4 to 14, whose mountains
    /// are stone under a snowcap; version 15's from it.
    pub mountains: Option<crate::mountain::MountainGround>,
    /// Impact craters (`intro-cutscene` design 23y, Necromoria): a bowl
    /// under a raised rim, scattered over the sphere. `None` everywhere
    /// but Necromoria's version 3.
    pub craters: Option<Craters>,
    /// The world's cities (`intro-cutscene` design 23y, Metropoline): where
    /// its towns are laid densely, block against block, round a few centres.
    /// `None` for every Tenebris version and the other worlds, whose towns
    /// are the site survey's scattered list. It does not enter the ground.
    pub cities: Option<Cities>,
    /// A garden world's farms (`intro-cutscene` design 23y, Solaria's
    /// settlements): a field plot's grass is tilled in the tops. `None` for
    /// every Tenebris version and every world but Solaria's version 3.
    pub farms: Option<crate::farms::Farms>,
    /// A world built over (`intro-cutscene` design 23y, Metropoline the
    /// ecumenopolis): every dry top paved, every lot built on
    /// ([`crate::ecumenopolis`]). `None` everywhere but Metropoline v4.
    pub ecumenopolis: Option<crate::ecumenopolis::Ecumenopolis>,
    /// A garden world's greens from its own ground (`intro-cutscene`
    /// design 54, [`crate::meadows`]): drawn, never in the ground. `None`
    /// everywhere but Solaria v4.
    pub meadows: Option<crate::meadows::Meadows>,
    /// A forest's rim thins into the open (`intro-cutscene` design 58,
    /// [`crate::forest_edge`]): drawn, never in the ground. `None`
    /// everywhere but Sequoia v4 and Solaria v5.
    pub forest_edge: Option<crate::forest_edge::ForestEdge>,
}

/// A city world's cities (`intro-cutscene` design 23y): the site survey
/// (`crate::sites::generate`) lays the fields' towns only inside them,
/// packed, and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cities {
    /// How many cities: the best walled-town places, `spacing_m` apart.
    pub count: u32,
    /// How far a city reaches from its centre, m.
    pub radius_m: f32,
    /// Between two cities' centres at least this, m.
    pub spacing_m: f32,
    /// A town's footprint in a city, m: half a template's grid diagonal, so
    /// it holds the grid at any turn.
    pub footprint_m: f32,
    /// The gap between two neighbouring towns' footprints in a city, m.
    pub gap_m: f32,
    /// The largest rise over a city town's footprint, m: its terraces take
    /// up the rest.
    pub flatness_m: f32,
}

impl Cities {
    /// Metropoline's (`intro-cutscene` design 23y).
    pub const METROPOLINE: Self = Self {
        count: 8,
        radius_m: 1_100.0,
        spacing_m: 3_000.0,
        footprint_m: 88.0,
        gap_m: 4.0,
        flatness_m: 20.0,
    };
}

/// The beach's back (generator version 12, `flora-v2` design 12.13, survey
/// F1): the dry ground just behind a warm beach, where the beach's acacias
/// stand now that nothing grows under the high water (design 12.11). It
/// reads the smooth surface field, never a neighbour's record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeachBack {
    /// How far over the beach's top (`sea + beach_band_m`) the back
    /// reaches, m.
    pub rise_m: f32,
    /// How far from a beach the back reaches, m.
    pub reach_m: f32,
    /// The warm belt: `|y|` at most this.
    pub warm_latitude: f32,
}

impl BeachBack {
    /// Version 12's (`flora-v2` design 12.13).
    pub const V12: Self = Self {
        rise_m: 3.0,
        reach_m: 12.0,
        warm_latitude: 0.64,
    };
}

/// Where a swamp stands (generator version 11, `swamps` design): low, wet
/// land by the sea and by the rivers, and how its pools and mud lie. Every
/// term reads a smooth field (height, moisture, a river's distance and
/// level, a patch noise), never a cell's neighbours, so a swamp is a place
/// with edges a walker crosses, not a speckle of single cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swamps {
    /// The moisture a coastal swamp begins at and the moisture it reaches
    /// its full height at: below `wet_from` none, between them a lower one.
    pub wet_from: f32,
    pub wet_full: f32,
    /// How high over the sea a coastal swamp reaches at full wetness, m.
    pub coast_m: f32,
    /// A river's swamp: how far past its banks it spreads, m, and how far
    /// over the reach's water the ground may stand, m. Wetter ground than
    /// `river_wet_from` only.
    pub river_m: f32,
    pub river_rise_m: f32,
    pub river_wet_from: f32,
    /// Open water and mud: a patch field of this size, m. A swamp cell is a
    /// pool where the field is over `pool_above` and the ground round it
    /// holds water ([`swamp_pool_held`]); a cell that holds none is mud
    /// where the field is over `mud_above`, the wettest of the patches, and
    /// moss where it is not.
    pub patch_m: f32,
    pub pool_above: f32,
    pub mud_above: f32,
}

impl Swamps {
    /// Version 12's (`swamps` design, "Measured" and decision 2).
    pub const V12: Self = Self {
        wet_from: 0.47,
        wet_full: 0.56,
        coast_m: 12.0,
        river_m: 40.0,
        river_rise_m: 3.0,
        river_wet_from: 0.47,
        patch_m: 36.0,
        pool_above: 0.3,
        mud_above: 0.6,
    };
}

/// A second ridge field, wider than the mountain field and standing only in
/// the rockiest regions, so the ranges rise tall and wide there while the
/// lowland stays where it was (`taller-mountains` decision 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranges {
    /// How many times as wide as the mountain field (`mountain_m`) the
    /// range field runs.
    pub widen: f32,
    /// Its weight in the normalised height, as `mountain_height` is the
    /// mountain field's.
    pub height: f32,
    /// The rocky field value (`rockiness`) where the ranges begin, and how
    /// much further they take to reach full height.
    pub from: f32,
    pub ease: f32,
}

impl TerrainConfig {
    /// The main body's generator as the running build makes a new world:
    /// the newest version [`Self::for_version`] carries.
    pub const TENEBRIS: Self = Self::TENEBRIS_V18;

    /// Generator version 18 (`rivers-reach-the-sea` design 10, the owner
    /// 2026-12-05 on a river mouth's staircase of pools: "it's a bug not a
    /// new feature"): version 17 with its rivers coming down to the sea as
    /// rapids over their last four cells, one fall only off a cliff, into a
    /// mouth that widens. Off the rivers' valleys it is version 17.
    pub const TENEBRIS_V18: Self = Self {
        rivers: Some(crate::rivers::RiverSettings::V18),
        ..Self::TENEBRIS_V17
    };

    /// Generator version 17 (`rivers-reach-the-sea`, the owner 2026-12-04:
    /// "there are rivers in the game that dont pour out to sea"): version 16
    /// with every river reaching the open sea. A river that met sea-level
    /// water shut in by land runs through it and on to the sea, at the sea's
    /// level from there; a mouth comes down to the sea's level and raises no
    /// bank over ground under the sea. Off the rivers' valleys it is version
    /// 16.
    pub const TENEBRIS_V17: Self = Self {
        rivers: Some(crate::rivers::RiverSettings::V17),
        ..Self::TENEBRIS_V16
    };

    /// Generator version 16 (`ocean-environments` design B30, "reefs should
    /// increase to 10%"): version 15 with more reef. Every height, biome and
    /// land top is version 15's; under the sea a reef stands on warm water
    /// down to 18 C (20 C before), to 12 m deep and to 25 m in its zones,
    /// takes kelp's warm end, and is more rock and less floor
    /// (`OceanPlaces::V16`, `SeaCells::V16`): about a tenth of the sea where
    /// version 15's is a quarter of a percent.
    pub const TENEBRIS_V16: Self = Self {
        ocean: Some(crate::ocean::places::OceanPlaces::V16),
        sea_cells: Some(crate::ocean::cells::SeaCells::V16),
        ..Self::TENEBRIS_V15
    };

    /// Generator version 15 (`mountain-ground`, approved 2026-11-20): version
    /// 14 with the mountain ground. Every height and biome is version 14's;
    /// a Mountains cell that is flat takes alpine turf or soil under a
    /// ragged snow line lowered to about 170 m and snow over it, a crest
    /// over the line is scoured to stone, and the range stands firs and
    /// krummholz to a tree line (`TreeTable::V15`). 13 was never shipped.
    pub const TENEBRIS_V15: Self = Self {
        mountains: Some(crate::mountain::MountainGround::V15),
        trees: crate::flora::TreeTable::V15,
        ..Self::TENEBRIS_V14
    };

    /// Generator version 14 (`ocean-environments` design B24): version 12
    /// with the sea's cells. Every height, biome and land top is version
    /// 12's; under the sea a reef's top is reef rock in patches, a vent's
    /// basalt with mussel beds, and polar water stands floes of sea ice one
    /// cell high. 13 was planned for `mountain-ground`, not built; built
    /// later, it takes the next number on this config.
    pub const TENEBRIS_V14: Self = Self {
        sea_cells: Some(crate::ocean::cells::SeaCells::V14),
        ..Self::TENEBRIS_V12
    };

    /// Generator version 11 (`river-downhill`): version 10 with rivers that
    /// never run uphill. A river's water is the lowest bank clamp met along
    /// its line from its spring, so it falls or stays level downstream, and
    /// its bed is carved under that. Off the rivers' valleys it is version 10.
    pub const TENEBRIS_V11: Self = Self {
        rivers: Some(crate::rivers::RiverSettings::V11),
        ..Self::TENEBRIS_V10
    };

    /// Generator version 12 (`swamps`): version 11 with swamps on the low
    /// wet land by the sea and the rivers, several percent of the land where
    /// version 11 had about one, with pools and mud in patches. Every height
    /// is version 11's, so its rivers, sea and sites are too; only which
    /// biome the low wet land is, and so its top block and its trees, moves.
    pub const TENEBRIS_V12: Self = Self {
        swamps: Some(Swamps::V12),
        beach_back: Some(BeachBack::V12),
        ..Self::TENEBRIS_V11
    };

    /// Generator version 10 (`flora-v2` design 12): version 9 with M13's
    /// forests, as dense as the approved mockup draws them, and the beach's
    /// sand standing its acacias. The ground (heights, biomes, top blocks)
    /// is version 9's; only where trees stand moves.
    pub const TENEBRIS_V10: Self = Self {
        trees: crate::flora::TreeTable::V10,
        ore: Some(crate::ore::OreVeins::V10),
        ..Self::TENEBRIS_V9
    };

    /// Generator version 9 (`ocean-environments` design B15): version 8 with
    /// its reefs back. Version 8 kept a reef clear of every point of a noise
    /// channel, which runs through the open sea too, and so lost almost every
    /// reef version 7 had; version 9 clears a reef only near a channel's
    /// mouth or a river's reach. The ground is version 8's: only where the
    /// sea's pieces stand changes.
    pub const TENEBRIS_V9: Self = Self {
        ocean: Some(crate::ocean::places::OceanPlaces::V9),
        ..Self::TENEBRIS_V8
    };

    /// Generator version 8 (`ocean-environments` design 13): version 7 with
    /// rivers that run down to the sea reach by reach, from one drainage map
    /// of the body (`crate::rivers`), and its marsh pools only where a rim
    /// holds them. Version 7's noise channels stay, as the sea's inlets. Off
    /// the rivers' valleys and the marsh it is version 7.
    pub const TENEBRIS_V8: Self = Self {
        rivers: Some(crate::rivers::RiverSettings::V8),
        ..Self::TENEBRIS_V7
    };

    /// Generator version 7 (`ocean-environments` design B10): version 6
    /// with the sea's places. The land, the biomes and the sea's mask are
    /// version 6's; the floor along a trench line is carved toward 140 m,
    /// and reefs, kelp, vents and polar sea are placed by
    /// `ocean::places::environment`, which the pieces, the spawner and the map
    /// read.
    pub const TENEBRIS_V7: Self = Self {
        ocean: Some(crate::ocean::places::OceanPlaces::V7),
        ..Self::TENEBRIS_V6
    };

    /// Generator version 6 (`taller-mountains`, survey H1 to H3, "Accept
    /// everything as recommended"): version 5 with mountain ranges three
    /// times as wide as the mountain field and three times its weight, in
    /// the rockiest quarter of the land, in place of the regional uplift,
    /// which its threshold kept from ever firing. The snowcap stands at
    /// 200 m, so a summit wears snow over bare rock (decision 3, measured:
    /// the Mountains biome keeps its 105 m and is 4.8% of the land). The
    /// lowland is version 5's. The desert is half version 5's, a sixth of the
    /// temperate land where it was a third, and what it gives up goes evenly
    /// to the fields and the jungle (`fewer-deserts`, survey B6: "10.5 %
    /// desert").
    pub const TENEBRIS_V6: Self = Self {
        ranges: Some(Ranges {
            widen: 3.0,
            height: 2.4,
            from: 0.567,
            ease: 0.1,
        }),
        rocky_uplift_m: 0.0,
        mountain_snowcap_elev_m: 200.0,
        desert_below: 0.422,
        wet_above: 0.524,
        ..Self::TENEBRIS_V5
    };

    /// Generator version 5 (`bigger-biomes`, survey B1 and B2): version 4's
    /// land, with the moisture that divides the temperate land four times as
    /// wide (750 m, sixteen times the area) and its thresholds moved to where
    /// the measured field gives fields, desert, and jungle with swamp about a
    /// third each (the design's measured table), and a desert's rock and a
    /// swamp's water laid by height, along the contours, rather than in bands
    /// along the latitude (survey G1, decision 7). Every altitude is version
    /// 4's.
    pub const TENEBRIS_V5: Self = Self {
        moisture_m: 750.0,
        desert_below: 0.468,
        wet_above: 0.544,
        strata_m: Some(7.0),
        ..Self::TENEBRIS_V4
    };

    /// Generator version 4, verbatim, as every world made before
    /// `bigger-biomes` was: the reference's scales and thresholds, the heights
    /// re-authored for a 4,800 m body (summits near 150 m, the floor near
    /// 90 m, about half the sphere land, measured). An old world keeps it
    /// (survey B3), so it is never edited: a later version is a new constant.
    pub const TENEBRIS_V4: Self = Self {
        seed: 0x5eed_2026,
        radius_m: 4_800.0,
        finest_level: 11,
        continent_scale: 1.6,
        mountain_m: 686.0,
        hill_m: 60.0,
        detail_m: 25.0,
        continent_weight: 0.7,
        mountain_height: 0.8,
        hill_amplitude_m: 6.0,
        detail_amplitude_m: 2.0,
        land_bias: -0.05,
        ocean_depth_power: 1.1,
        land_scale_m: 210.0,
        ocean_scale_m: 320.0,
        sea_level_m: 0.0,
        beach_band_m: 2.0,
        island_scale: 4.0,
        island_threshold: 0.68,
        island_height_m: 12.0,
        river_m: 231.0,
        river_threshold: 0.86,
        river_depth_m: 3.0,
        river_max_elev_m: 40.0,
        shore_band_m: 6.0,
        shore_flatten: 0.5,
        rocky_scale: 2.0,
        rocky_above: 0.72,
        rocky_uplift_m: 60.0,
        moisture_m: 188.0,
        desert_below: 0.36,
        wet_above: 0.64,
        swamp_max_elev_m: 5.0,
        mountain_elev_m: 105.0,
        mountain_snowcap_elev_m: 150.0,
        snow_line_m: 100.0,
        stone_line_m: 140.0,
        cold_latitude: 0.875,
        polar_latitude: 0.95,
        desert_rock_frac: 0.14,
        strata_m: None,
        ranges: None,
        ocean: None,
        rivers: None,
        trees: crate::flora::TreeTable::V4,
        flora: crate::flora_kit::FloraKit::Tenebris,
        ore: None,
        swamps: None,
        beach_back: None,
        sea_cells: None,
        mountains: None,
        craters: None,
        cities: None,
        farms: None,
        ecumenopolis: None,
        meadows: None,
        forest_edge: None,
    };
}

/// Impact craters: a jittered scatter on a grid in planet metres, each a
/// bowl `depth_m` deep at its middle under a rim `rim_m` high that falls
/// away over a third of its radius past the edge (M41's dead kit:
/// `CR`, a bowl three cells deep inside a one-cell rim).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Craters {
    /// The scatter's grid spacing, metres: at most one crater a cell.
    pub spacing_m: f32,
    /// The share of grid cells that hold a crater.
    pub chance: f32,
    /// Smallest and largest radius, metres.
    pub radius_m: (f32, f32),
    /// Depth at the middle as a share of the radius, and the rim's height
    /// as a share of the radius.
    pub depth: f32,
    pub rim: f32,
}

impl Craters {
    /// The ground at `d` with every crater near it pressed in.
    fn apply(&self, cfg: &TerrainConfig, d: Vec3, base: f32) -> f32 {
        let p = d * cfg.radius_m / self.spacing_m;
        let cell = p.floor();
        let mut height = base;
        let seed = (cfg.seed ^ CRATER_SEED_SALT) as i32;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let (x, y, z) = (cell.x as i32 + dx, cell.y as i32 + dy, cell.z as i32 + dz);
                    let roll = |k: i32| {
                        (hash(x, y, z, seed.wrapping_add(k)) as u32 & 0xffff) as f32 / 65_536.0
                    };
                    if roll(0) >= self.chance {
                        continue;
                    }
                    let centre =
                        Vec3::new(x as f32 + roll(1), y as f32 + roll(2), z as f32 + roll(3));
                    let Some(on) = centre.try_normalize() else {
                        continue;
                    };
                    let r = self.radius_m.0 + (self.radius_m.1 - self.radius_m.0) * roll(4);
                    // The chord, not the arc: at a few metres on a sphere of
                    // kilometres the arc's acos is all rounding in f32, and
                    // the two agree to a millimetre at a crater's size.
                    let along = (d - on).length() * cfg.radius_m / r;
                    // One continuous profile: the bowl rises to the rim's
                    // height at the edge, and the rim falls away outside.
                    if along < 1.0 {
                        height +=
                            self.rim * r * along * along - self.depth * r * (1.0 - along * along);
                    } else if along < 1.35 {
                        let t = (along - 1.0) / 0.35;
                        height += self.rim * r * (1.0 - t) * (1.0 - t);
                    }
                }
            }
        }
        height
    }
}
/// The generators of the worlds that are not Tenebris (`intro-cutscene`
/// design 23t): each its own id, at its own version. A save's generator
/// is a Tenebris version ([`TerrainConfig::for_version`]), which none of
/// these is, so no save names one and no save changes for them. An id is
/// the world's number times a thousand plus its version: a later version
/// of a world is the next id, carried beside the first, never an edit of it.
pub mod worlds {
    /// Sequoia, Tenebris's sister in Aubade, version 1.
    pub const SEQUOIA_V1: u32 = 1_001;
    /// Necromoria, the dead world under a red dwarf, version 1.
    pub const NECROMORIA_V1: u32 = 2_001;
    /// Solaria, the garden world, version 1.
    pub const SOLARIA_V1: u32 = 3_001;
    /// Metropoline, the city world, version 1.
    pub const METROPOLINE_V1: u32 = 4_001;
    /// Sequoia at its own size (`intro-cutscene` design 23x): 7,200 m at
    /// level 12.
    pub const SEQUOIA_V2: u32 = 1_002;
    /// Necromoria at its own size: 3,600 m at level 11.
    pub const NECROMORIA_V2: u32 = 2_002;
    /// Metropoline at its own size: 9,600 m at level 12.
    pub const METROPOLINE_V2: u32 = 4_002;
    /// Necromoria after M41's dead kit (`intro-cutscene` design 23y): grey
    /// regolith over basalt, craters.
    pub const NECROMORIA_V3: u32 = 2_003;
    /// Sequoia with its own flora (`intro-cutscene` design 23y): v2's ground.
    pub const SEQUOIA_V3: u32 = 1_003;
    /// Solaria with its own flora and palette: v1's ground.
    pub const SOLARIA_V2: u32 = 3_002;
    /// Metropoline with its cities (design 23y): v2's ground, its towns laid
    /// densely round its city centres.
    pub const METROPOLINE_V3: u32 = 4_003;
    /// Solaria with its farms (design 23y, Solaria's settlements): v2's
    /// ground and flora, its fields' grass tilled.
    pub const SOLARIA_V3: u32 = 3_003;
    /// Metropoline the ecumenopolis (design 23y): v2's ground, every dry top
    /// paved and every lot built on; no cities of towns.
    pub const METROPOLINE_V4: u32 = 4_004;
    /// Metropoline with more sea (design 52): v4 at a lower land bias, about
    /// 46 % of it sea where v4 had 30 %.
    pub const METROPOLINE_V5: u32 = 4_005;
    /// Solaria with its greens from its own ground (design 54): v3's ground,
    /// flora and farms, cell for cell, and its meadows' shade.
    pub const SOLARIA_V4: u32 = 3_004;
    /// Sequoia with its forests thinning into the open (design 58): v3's
    /// ground and flora, cell for cell, and its forest edges' bands.
    pub const SEQUOIA_V4: u32 = 1_004;
    /// Solaria with its forests thinning into the open (design 58): v4's
    /// ground, flora, farms and meadows, and its forest edges' bands.
    pub const SOLARIA_V5: u32 = 3_005;
    /// Every world generator this build carries.
    pub const ALL: [u32; 17] = [
        SEQUOIA_V1,
        NECROMORIA_V1,
        SOLARIA_V1,
        METROPOLINE_V1,
        SEQUOIA_V2,
        NECROMORIA_V2,
        METROPOLINE_V2,
        NECROMORIA_V3,
        SEQUOIA_V3,
        SOLARIA_V2,
        METROPOLINE_V3,
        SOLARIA_V3,
        METROPOLINE_V4,
        METROPOLINE_V5,
        SOLARIA_V4,
        SEQUOIA_V4,
        SOLARIA_V5,
    ];
}

impl TerrainConfig {
    /// Sequoia v1 (`star-systems` design 1, the sister): an archipelago
    /// (the continents pushed under a raised sea, a lower island gate,
    /// more rivers), few deserts, and dense groves on its sod. Tenebris's
    /// newest ground otherwise, on its own seed; its look (brown air, green
    /// water, the redwood and sporewood sheets) is data in the app.
    pub const SEQUOIA_V1: Self = Self {
        seed: 0x5e90_1a01,
        land_bias: -0.09,
        island_scale: 5.0,
        island_threshold: 0.56,
        island_height_m: 16.0,
        river_threshold: 0.80,
        river_max_elev_m: 60.0,
        desert_below: 0.30,
        wet_above: 0.50,
        cold_latitude: 0.92,
        polar_latitude: 0.97,
        trees: crate::flora::TreeTable {
            density: [0, 6, 70, 0, 120, 60, 40, 77],
            ..crate::flora::TreeTable::V15
        },
        ..Self::TENEBRIS_V16
    };

    /// Necromoria v1: a dead world. All land, lifted clear of its sea so no
    /// water stands on it, every lowland a desert of rock bands, mountains
    /// bare to their tops, no ice, no rivers, no swamps, no sea life and no
    /// trees.
    pub const NECROMORIA_V1: Self = Self {
        seed: 0x0de4_d001,
        land_bias: 1.0,
        land_scale_m: 70.0,
        ocean_depth_power: 1.0,
        island_threshold: 2.0,
        desert_below: 2.0,
        wet_above: 3.0,
        // all rock, no sand: nothing stands on it (a desert's sand stands cacti)
        desert_rock_frac: 1.0,
        mountain_elev_m: 110.0,
        strata_m: Some(5.0),
        mountain_snowcap_elev_m: 10_000.0,
        snow_line_m: 10_000.0,
        stone_line_m: 10_000.0,
        cold_latitude: 2.0,
        polar_latitude: 2.0,
        ocean: None,
        rivers: None,
        swamps: None,
        beach_back: None,
        sea_cells: None,
        mountains: None,
        trees: crate::flora::TreeTable {
            density: [0; 8],
            ..crate::flora::TreeTable::V15
        },
        // no tree and no cactus (`intro-cutscene` design 23y)
        flora: crate::flora_kit::FloraKit::Barren,
        ..Self::TENEBRIS_V16
    };

    /// Solaria v1: a garden world. More land, wet and mild: meadows and
    /// jungle under trees, a little desert, small caps.
    pub const SOLARIA_V1: Self = Self {
        seed: 0x501a_0001,
        land_bias: 0.06,
        desert_below: 0.30,
        wet_above: 0.47,
        cold_latitude: 0.94,
        polar_latitude: 0.98,
        trees: crate::flora::TreeTable {
            density: [0, 20, 110, 0, 170, 80, 60, 77],
            ..crate::flora::TreeTable::V15
        },
        ..Self::TENEBRIS_V16
    };

    /// Metropoline v1: the city world's ground, broad mild plains for its
    /// towns to stand on, few trees between them.
    pub const METROPOLINE_V1: Self = Self {
        seed: 0x3e70_0001,
        land_bias: 0.12,
        mountain_height: 0.5,
        desert_below: 0.30,
        wet_above: 0.70,
        trees: crate::flora::TreeTable {
            density: [0, 4, 12, 0, 40, 20, 20, 30],
            ..crate::flora::TreeTable::V15
        },
        ..Self::TENEBRIS_V16
    };

    /// Sequoia v2: v1's ground on the owner's 7,200 m at level 12, 2.12 m
    /// cells, the owner's own exception to the gold standard (`intro-cutscene`
    /// design 23x). The land-scale fields are metres, so the bigger body has
    /// more of its hills, not bigger ones.
    pub const SEQUOIA_V2: Self = Self {
        radius_m: 7_200.0,
        finest_level: 12,
        ..Self::SEQUOIA_V1
    };

    /// Necromoria v2: v1's ground on 3,600 m at level 11, 2.12 m cells
    /// (design 23x; the radius a recommendation taken).
    pub const NECROMORIA_V2: Self = Self {
        radius_m: 3_600.0,
        finest_level: 11,
        ..Self::NECROMORIA_V1
    };

    /// Necromoria v3 (`intro-cutscene` design 23y, after M41's dead kit):
    /// v2's world with its lowland tops grey regolith dust (sand, drawn
    /// from the regolith sheet) over basalt, bare rock only in patches,
    /// and craters pressed into it: bowls 6 to 30 m across under a low rim.
    pub const NECROMORIA_V3: Self = Self {
        desert_rock_frac: 0.12,
        craters: Some(Craters {
            spacing_m: 70.0,
            chance: 0.35,
            radius_m: (3.0, 15.0),
            depth: 0.22,
            rim: 0.08,
        }),
        ..Self::NECROMORIA_V2
    };

    /// Metropoline v2: v1's ground on 9,600 m at level 12, the gold
    /// standard's 2.833 m cell one rung up (design 23x).
    pub const METROPOLINE_V2: Self = Self {
        radius_m: 9_600.0,
        finest_level: 12,
        ..Self::METROPOLINE_V1
    };

    /// Sequoia v3: v2's ground with Sequoia's own flora (`intro-cutscene`
    /// design 23y): giant redwoods, young redwoods and glowing mushrooms.
    pub const SEQUOIA_V3: Self = Self {
        flora: crate::flora_kit::FloraKit::Sequoia,
        // Giants stand further apart than v2's groves (a bole two cells
        // across, a crown nine metres wide): about half the trees.
        trees: crate::flora::TreeTable {
            density: [0, 6, 34, 0, 60, 34, 26, 50],
            ..crate::flora::TreeTable::V15
        },
        ..Self::SEQUOIA_V2
    };

    /// Solaria v2: v1's ground with Solaria's own flora (design 23y):
    /// yellow-green orchard, blossom and parasol trees.
    pub const SOLARIA_V2: Self = Self {
        flora: crate::flora_kit::FloraKit::Solaria,
        ..Self::SOLARIA_V1
    };

    /// Solaria v3: v2's ground and flora with its farms (design 23y,
    /// Solaria's settlements): the fields' grass tilled, nothing else moved.
    pub const SOLARIA_V3: Self = Self {
        farms: Some(crate::farms::Farms::SOLARIA),
        ..Self::SOLARIA_V2
    };

    /// Solaria v4 (design 54, the owner: "the green is also kinda too
    /// uniform"): v3's ground, flora and farms, cell for cell, with its
    /// meadows' shade by biome, height and patch, its wildflower cells and
    /// each plant's own green (`crate::meadows`).
    pub const SOLARIA_V4: Self = Self {
        meadows: Some(crate::meadows::Meadows::SOLARIA),
        ..Self::SOLARIA_V3
    };

    /// Sequoia v4 (design 58, the owner: "can we blend the tree line better
    /// for planets?"): v3's ground and flora, cell for cell, with its forest
    /// edges' bands (`crate::forest_edge`).
    pub const SEQUOIA_V4: Self = Self {
        forest_edge: Some(crate::forest_edge::ForestEdge::SEQUOIA),
        ..Self::SEQUOIA_V3
    };

    /// Solaria v5 (design 58): v4's ground, flora, farms and meadows, cell
    /// for cell, with its forest edges' bands.
    pub const SOLARIA_V5: Self = Self {
        forest_edge: Some(crate::forest_edge::ForestEdge::SOLARIA),
        ..Self::SOLARIA_V4
    };

    /// Metropoline v3: v2's ground with its cities (design 23y).
    pub const METROPOLINE_V3: Self = Self {
        cities: Some(Cities::METROPOLINE),
        ..Self::METROPOLINE_V2
    };

    /// Metropoline v4, the ecumenopolis (design 23y): v2's ground, every dry
    /// top paved, every lot built on, no tree or plant, and no cities of
    /// towns (v3's are gone; v3 is carried beside it).
    pub const METROPOLINE_V4: Self = Self {
        ecumenopolis: Some(crate::ecumenopolis::Ecumenopolis::METROPOLINE),
        flora: crate::flora_kit::FloraKit::Barren,
        trees: crate::flora::TreeTable {
            density: [0; 8],
            ..crate::flora::TreeTable::V15
        },
        ..Self::METROPOLINE_V2
    };

    /// Metropoline v5 (design 52, the owner: "more oceans"): v4 with its
    /// continents pushed down (land bias 0.12 to 0.04), so about 46 % of it
    /// is sea; the city, its paving and its bare flora as v4's.
    pub const METROPOLINE_V5: Self = Self {
        land_bias: 0.04,
        ..Self::METROPOLINE_V4
    };

    /// The config a generator id names: a Tenebris version, or one of
    /// [`worlds`]. `None` for an id this build does not carry.
    pub fn for_generator(id: u32) -> Option<Self> {
        Self::for_version(id).or(match id {
            worlds::SEQUOIA_V1 => Some(Self::SEQUOIA_V1),
            worlds::NECROMORIA_V1 => Some(Self::NECROMORIA_V1),
            worlds::SOLARIA_V1 => Some(Self::SOLARIA_V1),
            worlds::METROPOLINE_V1 => Some(Self::METROPOLINE_V1),
            worlds::SEQUOIA_V2 => Some(Self::SEQUOIA_V2),
            worlds::NECROMORIA_V2 => Some(Self::NECROMORIA_V2),
            worlds::NECROMORIA_V3 => Some(Self::NECROMORIA_V3),
            worlds::METROPOLINE_V2 => Some(Self::METROPOLINE_V2),
            worlds::SEQUOIA_V3 => Some(Self::SEQUOIA_V3),
            worlds::SOLARIA_V2 => Some(Self::SOLARIA_V2),
            worlds::METROPOLINE_V3 => Some(Self::METROPOLINE_V3),
            worlds::SOLARIA_V3 => Some(Self::SOLARIA_V3),
            worlds::METROPOLINE_V4 => Some(Self::METROPOLINE_V4),
            worlds::METROPOLINE_V5 => Some(Self::METROPOLINE_V5),
            worlds::SOLARIA_V4 => Some(Self::SOLARIA_V4),
            worlds::SEQUOIA_V4 => Some(Self::SEQUOIA_V4),
            worlds::SOLARIA_V5 => Some(Self::SOLARIA_V5),
            _ => None,
        })
    }

    /// Mean centre-to-centre cell width at the body's finest level, metres:
    /// `1.2087 * R / 2^L`, measured on the unit sphere (CLAUDE.md, the hex
    /// size gold standard).
    pub fn cell_width_m(&self) -> f32 {
        1.2087 * self.radius_m / (1u32 << self.finest_level) as f32
    }
}

impl TerrainConfig {
    /// The config a generator version names, or `None` for a version this
    /// build does not carry, which a save naming it is refused over rather
    /// than opened as something else (`bigger-biomes` decision 3).
    pub fn for_version(version: u32) -> Option<Self> {
        match version {
            4 => Some(Self::TENEBRIS_V4),
            5 => Some(Self::TENEBRIS_V5),
            6 => Some(Self::TENEBRIS_V6),
            7 => Some(Self::TENEBRIS_V7),
            8 => Some(Self::TENEBRIS_V8),
            9 => Some(Self::TENEBRIS_V9),
            10 => Some(Self::TENEBRIS_V10),
            11 => Some(Self::TENEBRIS_V11),
            12 => Some(Self::TENEBRIS_V12),
            14 => Some(Self::TENEBRIS_V14),
            15 => Some(Self::TENEBRIS_V15),
            16 => Some(Self::TENEBRIS_V16),
            17 => Some(Self::TENEBRIS_V17),
            18 => Some(Self::TENEBRIS_V18),
            _ => None,
        }
    }
}

impl TerrainConfig {
    /// The ground the city survey reads (`crate::sites::generate`): version
    /// 8's sites are version 7's, the list the owner approved for a new
    /// world, so a version with rivers surveys the ground without them
    /// (`ocean-environments` design 13).
    pub fn site_ground(&self) -> Self {
        Self {
            rivers: None,
            // Version 11's swamps are not surveyed either (`swamps` decision
            // 6): its sites are version 10's, the list approved for a new
            // world. Nor its beach's back (`flora-v2` 12.13), which only the
            // trees read.
            swamps: None,
            beach_back: None,
            sea_cells: None,
            // Version 15's mountain tops are not surveyed: its sites are
            // version 14's.
            mountains: None,
            ..*self
        }
    }

    /// The ground the climate reads (`crate::atmosphere`): version 11
    /// without its swamps, so its settled climate is version 10's (`swamps`
    /// decision 7).
    pub fn climate_ground(&self) -> Self {
        Self {
            swamps: None,
            beach_back: None,
            // Version 14's sea cells are drawn and dug, not weather.
            sea_cells: None,
            // Nor version 15's mountain tops: its climate is version 14's.
            mountains: None,
            // Nor version 17's mouths (`rivers-reach-the-sea` design 6) or
            // version 18's rapids (design 10.5): their climate is version
            // 16's.
            rivers: if self.rivers == Some(crate::rivers::RiverSettings::V17)
                || self.rivers == Some(crate::rivers::RiverSettings::V18)
            {
                Some(crate::rivers::RiverSettings::V11)
            } else {
                self.rivers
            },
            ..*self
        }
    }
}

impl Default for TerrainConfig {
    fn default() -> Self {
        Self::TENEBRIS
    }
}

impl TerrainConfig {
    /// The unit-sphere frequency a land-scale field runs at: a feature of
    /// `metres` on this body. This one line is the whole of the planet-scale
    /// / land-scale distinction.
    pub fn scale_of(&self, metres: f32) -> f32 {
        self.radius_m / metres.max(1.0)
    }
}

/// Salts that decorrelate the seeded fields from the elevation octaves. The
/// reference's values; part of the generator's identity, not tunables.
const MOISTURE_SEED_SALT: u64 = 0xB10E_5EED;
const ROCKY_SEED_SALT: u64 = 0x0C0C_5EED;
const RIVER_SEED_SALT: u64 = 0x217E_5EED;
const ISLAND_SEED_SALT: u64 = 0x151A_D5ED;
const CRATER_SEED_SALT: u64 = 0xC2A7_E255;
const SWAMP_PATCH_SALT: u64 = 0x5A4D_9001;

// ---- The noise primitive: 3D gradient noise, seeded, bit for bit ----------

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn hash(x: i32, y: i32, z: i32, seed: i32) -> i32 {
    let mut h =
        seed ^ x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ z.wrapping_mul(1274126177);
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1103515245);
    h ^= ((h as u32) >> 16) as i32;
    h
}

fn grad(hash: i32, x: f32, y: f32, z: f32) -> f32 {
    let h = hash & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 {
        y
    } else if h == 12 || h == 14 {
        x
    } else {
        z
    };
    (if h & 1 != 0 { -u } else { u }) + (if h & 2 != 0 { -v } else { v })
}

/// Seeded 3D gradient noise in [-1, 1]: the reference's `gnoise3d_seed`.
pub fn gradient_noise(seed: u64, x: f32, y: f32, z: f32) -> f32 {
    let s = (((seed & 0xFFFF_FFFF) as u32) ^ (((seed >> 32) & 0xFFFF_FFFF) as u32)) as i32;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let fz = z - iz as f32;
    let u = fade(fx);
    let v = fade(fy);
    let w = fade(fz);
    let g000 = grad(hash(ix, iy, iz, s), fx, fy, fz);
    let g100 = grad(hash(ix + 1, iy, iz, s), fx - 1.0, fy, fz);
    let g010 = grad(hash(ix, iy + 1, iz, s), fx, fy - 1.0, fz);
    let g110 = grad(hash(ix + 1, iy + 1, iz, s), fx - 1.0, fy - 1.0, fz);
    let g001 = grad(hash(ix, iy, iz + 1, s), fx, fy, fz - 1.0);
    let g101 = grad(hash(ix + 1, iy, iz + 1, s), fx - 1.0, fy, fz - 1.0);
    let g011 = grad(hash(ix, iy + 1, iz + 1, s), fx, fy - 1.0, fz - 1.0);
    let g111 = grad(
        hash(ix + 1, iy + 1, iz + 1, s),
        fx - 1.0,
        fy - 1.0,
        fz - 1.0,
    );
    let a = lerp(lerp(g000, g100, u), lerp(g010, g110, u), v);
    let b = lerp(lerp(g001, g101, u), lerp(g011, g111, u), v);
    lerp(a, b, w)
}

/// fBm over the gradient noise, the seed stirred per octave, in [-1, 1].
pub fn fractal(
    seed: u64,
    p: Vec3,
    period: f32,
    octaves: u32,
    persistence: f32,
    lacunarity: f32,
) -> f32 {
    let mut value = 0.0f32;
    let mut max_value = 0.0f32;
    let mut amplitude = 1.0f32;
    let mut frequency = period;
    for i in 0..octaves {
        let n = gradient_noise(
            seed.wrapping_add(i as u64 * 1117),
            p.x * frequency,
            p.y * frequency,
            p.z * frequency,
        );
        value += n * amplitude;
        max_value += amplitude;
        amplitude *= persistence;
        frequency *= lacunarity;
    }
    value / max_value
}

/// Ridged fBm: `(1 - |n|)^2` per octave, so every octave adds a crease and the
/// crests connect, in [0, 1].
pub fn ridged(
    seed: u64,
    p: Vec3,
    period: f32,
    octaves: u32,
    persistence: f32,
    lacunarity: f32,
) -> f32 {
    let mut value = 0.0f32;
    let mut max_value = 0.0f32;
    let mut amplitude = 1.0f32;
    let mut frequency = period;
    for i in 0..octaves {
        let n = gradient_noise(
            seed.wrapping_add(i as u64 * 1117),
            p.x * frequency,
            p.y * frequency,
            p.z * frequency,
        );
        let ridge = 1.0f32 - n.abs();
        value += ridge * ridge * amplitude;
        max_value += amplitude;
        amplitude *= persistence;
        frequency *= lacunarity;
    }
    value / max_value
}

/// fBm remapped to [0, 1].
pub fn noise01(seed: u64, p: Vec3, scale: f32, octaves: u32) -> f32 {
    (fractal(seed, p, scale, octaves, 0.5, 2.0) * 0.5 + 0.5).clamp(0.0, 1.0)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

// ---- The altitude ----------------------------------------------------------

/// Surface altitude in metres above the base radius at a unit direction,
/// unquantised. Negative is sea floor.
pub fn surface_altitude(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    let base = surface_altitude_unrivered(cfg, direction);
    if cfg.rivers.is_none() {
        return base;
    }
    crate::rivers::carve(cfg, direction, base)
}

/// [`surface_altitude`] before version 8's rivers.
pub fn surface_altitude_unrivered(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    let base = surface_altitude_uncratered(cfg, direction);
    match cfg.craters.as_ref() {
        Some(craters) => craters.apply(cfg, direction.normalize_or(Vec3::Y), base),
        None => base,
    }
}

fn surface_altitude_uncratered(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    let d = direction.normalize_or(Vec3::Y);
    let seed = cfg.seed;

    // Continental base: six octaves, biased toward land, then sign * |n|^0.8
    // so the land/ocean mask has crisp coasts instead of a gradient of shallows.
    let continent = fractal(seed, d, cfg.continent_scale, 6, 0.5, 2.0) + cfg.land_bias;
    let continent_value = continent.signum() * ((continent as f64).abs().powf(0.8) as f32);

    // Mountain ridges, multiplied by the land so ranges stand inland.
    let mountain_noise = ridged(seed, d, cfg.scale_of(cfg.mountain_m), 4, 0.5, 2.2);
    let land_factor = continent_value.max(0.0);
    let mountain_height = mountain_noise * land_factor * cfg.mountain_height;

    let hill_noise = fractal(seed, d, cfg.scale_of(cfg.hill_m), 3, 0.5, 2.0);
    let detail_noise = fractal(seed, d, cfg.scale_of(cfg.detail_m), 2, 0.5, 2.0);

    let mut height = continent_value * cfg.continent_weight;
    height += mountain_height;
    // The land-scale terms carry metres, so they are divided back out of the
    // budget the normalised height is about to be multiplied by. Raising the
    // summit therefore does not also roughen the ground underfoot.
    height += hill_noise
        * (cfg.hill_amplitude_m / cfg.land_scale_m)
        * if land_factor > 0.1 { 1.0 } else { 0.3 };
    height += detail_noise * (cfg.detail_amplitude_m / cfg.land_scale_m);

    // Normalised height to metres: a power curve on the ocean side so the
    // floor drops away past the beach.
    let mut base = if height >= 0.0 {
        height * cfg.land_scale_m
    } else {
        let ocean_factor = (height as f64).abs().powf(cfg.ocean_depth_power as f64) as f32;
        -ocean_factor * cfg.ocean_scale_m
    };

    let sea = cfg.sea_level_m;

    // Islands rise out of shallow sea; deep basins stay open water.
    if base < sea {
        let island = noise01(seed ^ ISLAND_SEED_SALT, d, cfg.island_scale, 3);
        if island > cfg.island_threshold {
            let t = smooth((island - cfg.island_threshold) / (1.0 - cfg.island_threshold));
            base += t * cfg.island_height_m;
        }
    }

    // Rivers: a ridged iso-line of a mid-frequency field, pulled to a bed
    // under the sea, on lowland only so channels never climb the peaks.
    if base > sea && base < sea + cfg.river_max_elev_m {
        let channel = river_channel(cfg, d);
        if channel > cfg.river_threshold {
            let t = smooth((channel - cfg.river_threshold) / (1.0 - cfg.river_threshold));
            let bed = sea - cfg.river_depth_m;
            base += (bed - base) * t;
        }
    }

    // Gentle shorelines: the slope is compressed toward the sea within the
    // band, so a beach wades in instead of stepping off.
    let offset = base - sea;
    if offset.abs() < cfg.shore_band_m {
        let t = (offset.abs() / cfg.shore_band_m).clamp(0.0, 1.0);
        let keep = 1.0 - cfg.shore_flatten * (1.0 - t);
        base = sea + offset * keep;
    }

    // Ranges, where the rocky field is high, above the beach only: a ridge
    // field wider than the mountains', so a taller summit is no steeper.
    if let Some(ranges) = cfg.ranges
        && base > sea + cfg.beach_band_m
    {
        let t = smooth(((rockiness(cfg, d) - ranges.from) / ranges.ease).clamp(0.0, 1.0));
        if t > 0.0 {
            let wide = ridged(
                seed,
                d,
                cfg.scale_of(cfg.mountain_m * ranges.widen),
                4,
                0.5,
                2.2,
            );
            base += t * wide * land_factor * ranges.height * cfg.land_scale_m;
        }
    }

    // Rocky highlands lift whole regions, above the beach only, so the
    // Mountains biome has country under it and the shoreline stays put.
    if base > sea + cfg.beach_band_m {
        let r = rockiness(cfg, d);
        if r > cfg.rocky_above {
            let t = smooth(((r - cfg.rocky_above) / (1.0 - cfg.rocky_above)).clamp(0.0, 1.0));
            return base + t * cfg.rocky_uplift_m;
        }
    }
    // The trench (version 7): the deep floor carved toward the column's
    // floor along the line where two plates close.
    if let Some(places) = cfg.ocean.as_ref() {
        return crate::ocean::places::carve_trench(cfg, places, d, base);
    }
    base
}

/// How strongly the river field carves at a direction, in [0, 1]: the ridged
/// iso-line of a mid-frequency field, which peaks where the raw noise sits
/// mid-range. Above `river_threshold` the carve fires. Public because finding
/// a watercourse by guessing at heights cannot tell one from a shallow bay,
/// and because the altitude and anything looking for a river must agree.
pub fn river_channel(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    let n = noise01(
        cfg.seed ^ RIVER_SEED_SALT,
        direction,
        cfg.scale_of(cfg.river_m),
        4,
    );
    1.0 - (2.0 * n - 1.0).abs()
}

/// Whether a direction is in a river: the noise channel's carve (versions 4
/// on; version 8 keeps it as the sea's inlets) or a version 8 river. One test for every reader (sites,
/// the sea's places, the fish, the coast walk), so they agree on a river.
pub fn in_river(cfg: &TerrainConfig, direction: Vec3) -> bool {
    let channel = river_channel(cfg, direction) > cfg.river_threshold;
    channel
        || cfg.rivers.as_ref().is_some_and(|_| {
            crate::rivers::at(cfg, direction).is_some_and(|here| here.across_m < here.half_width_m)
        })
}

/// The region field that drives the rocky uplift and the Mountains biome, in [0, 1].
pub fn rockiness(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    noise01(cfg.seed ^ ROCKY_SEED_SALT, direction, cfg.rocky_scale, 3)
}

/// Moisture in [0, 1] at a unit direction; 0 is bone dry.
pub fn moisture(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    noise01(
        cfg.seed ^ MOISTURE_SEED_SALT,
        direction,
        cfg.scale_of(cfg.moisture_m),
        4,
    )
}

// ---- The biome ---------------------------------------------------------------

/// One classification of a direction that every layer reads. The
/// discriminants are part of the interface: the record hands them to the
/// shaders, which key the foliage density and the tree's height off them.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Biome {
    Ocean,
    Beach,
    /// Temperate grass.
    Fields,
    /// Dry: sand broken by rock, no trees.
    Desert,
    /// Wet and warm: dense tall trees.
    Jungle,
    /// Wet lowland: groves, mud and pools.
    Swamp,
    /// High rock above the tree line.
    Mountains,
    /// The cold high-latitude band.
    Tundra,
}

/// Classify a direction. Elevation and latitude bands first (ocean, beach,
/// tundra, mountains), then the moisture field splits the temperate middle.
pub fn biome(cfg: &TerrainConfig, direction: Vec3) -> Biome {
    biome_at(cfg, direction, surface_altitude(cfg, direction))
}

/// Whether the generator made the water at `direction` fresh
/// (`fishing-anywhere` design 6): a river's water stands there (its reaches
/// and lakes), or the ground is a swamp whose top is a pool. Never in a
/// town's footprint, whose ground stands in for the river. The open sea, and
/// what it floods into a hole dug at the shore, are not.
pub fn fresh_water_at(cfg: &TerrainConfig, direction: Vec3) -> bool {
    let d = direction.normalize_or(Vec3::Y);
    if crate::settlement::ground::top(cfg, d).is_some() {
        return false;
    }
    if crate::rivers::floods(cfg, d) {
        return true;
    }
    let h = surface_altitude(cfg, d);
    biome_at(cfg, d, h) == Biome::Swamp && top_material(cfg, d, h) == Material::Water
}

/// [`biome`] with the altitude already in hand, which every column has.
pub fn biome_at(cfg: &TerrainConfig, direction: Vec3, surface_m: f32) -> Biome {
    let sea = cfg.sea_level_m;
    if surface_m < sea - 1.0 {
        return Biome::Ocean;
    }
    if surface_m < sea + cfg.beach_band_m {
        return Biome::Beach;
    }
    if direction.y.abs() > cfg.cold_latitude {
        return Biome::Tundra;
    }
    if surface_m > cfg.mountain_elev_m {
        return Biome::Mountains;
    }
    let m = moisture(cfg, direction);
    if m < cfg.desert_below {
        return Biome::Desert;
    }
    if let Some(swamps) = cfg.swamps.as_ref()
        && swamp_holds(cfg, swamps, direction, surface_m, m)
    {
        return Biome::Swamp;
    }
    if m > cfg.wet_above {
        return if surface_m < cfg.swamp_max_elev_m {
            Biome::Swamp
        } else {
            Biome::Jungle
        };
    }
    Biome::Fields
}

/// Whether version 11's swamp stands at a direction of temperate land with
/// moisture `m` (`swamps` decision 1): low over the sea for how wet it is,
/// or low over a river's water beside it. A smoothstep of the moisture sets
/// the coastal swamp's height, so it thins out toward the drier land rather
/// than stopping at a line.
pub fn swamp_holds(
    cfg: &TerrainConfig,
    swamps: &Swamps,
    direction: Vec3,
    surface_m: f32,
    m: f32,
) -> bool {
    let over_sea = surface_m - cfg.sea_level_m;
    let wet = ((m - swamps.wet_from) / (swamps.wet_full - swamps.wet_from)).clamp(0.0, 1.0);
    if over_sea < swamps.coast_m * smooth(wet) {
        return true;
    }
    if m < swamps.river_wet_from || cfg.rivers.is_none() {
        return false;
    }
    crate::rivers::beside(cfg, direction, swamps.river_m).is_some_and(|here| {
        over_sea - here.level as f32 <= swamps.river_rise_m * (0.5 + 0.5 * smooth(wet))
    })
}

/// Whether a version 11 swamp pool is held at `d` (`swamps` decision 3): the
/// ground round it stands a margin over the pool's floor all the way round,
/// read on three rings of 16 that span the cells' spread of widths (2.6 to
/// 3.1 m), so no neighbour, whichever way it lies, is lower. Version 8's
/// `rivers::rimmed` reads six points at one width, which a hex neighbour can
/// fall between; a pool it passes can spill.
pub fn swamp_pool_held(cfg: &TerrainConfig, direction: Vec3, surface_m: f32) -> bool {
    // Memoized in the river cache, by its inputs' bits: a hit is the answer
    // the rings would give (`swamps`, "Swamp water is not cached the way
    // rivers are"). 48 height samples a miss.
    let field = crate::rivers::field(cfg);
    let key = [
        direction.x.to_bits(),
        direction.y.to_bits(),
        direction.z.to_bits(),
        surface_m.to_bits(),
    ];
    if let Some(field) = field
        && let Some(held) = field.pool.get(&key)
    {
        field.hit();
        return held;
    }
    let held = swamp_pool_rings(cfg, direction, surface_m);
    if let Some(field) = field {
        field.miss();
        field.pool.put(key, held);
    }
    held
}

/// [`swamp_pool_held`] worked out: the three rings of 16.
fn swamp_pool_rings(cfg: &TerrainConfig, direction: Vec3, surface_m: f32) -> bool {
    const RINGS_M: [f32; 3] = [2.5, 2.9, 3.3];
    const MARGIN_M: f32 = 0.25;
    let d = direction.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
    let north = d.cross(east);
    let floor = surface_m.floor() + MARGIN_M;
    RINGS_M.iter().all(|&r| {
        (0..16).all(|k| {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let n = (d + (east * a.cos() + north * a.sin()) * (r / cfg.radius_m)).normalize();
            surface_altitude(cfg, n) >= floor
        })
    })
}

/// Whether a cell is version 12's beach back (`flora-v2` design 12.13,
/// survey F1): the dry ground just behind a warm beach, which stands the
/// beach's acacias. Dry and low (a surface from the beach's top,
/// `sea + beach_band_m`, which is over the high water, to `rise_m` over
/// it), warm, fields, jungle or desert by `biome`, and within `reach_m` of
/// a beach, read on two rings of eight points of the smooth surface field,
/// never a neighbour's record. The cheap tests go first; the rings only on
/// the strip. Always false where the config has no beach back (versions 4
/// to 11). Only where trees stand reads it: the biome and the top block
/// are the ground's.
pub fn beach_back(cfg: &TerrainConfig, direction: Vec3, surface_m: f32, biome: Biome) -> bool {
    let Some(back) = cfg.beach_back.as_ref() else {
        return false;
    };
    let top = cfg.sea_level_m + cfg.beach_band_m;
    if surface_m < top || surface_m >= top + back.rise_m {
        return false;
    }
    if direction.y.abs() > back.warm_latitude {
        return false;
    }
    if !matches!(biome, Biome::Fields | Biome::Jungle | Biome::Desert) {
        return false;
    }
    let d = direction.normalize_or(Vec3::Y);
    let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
    let north = d.cross(east);
    let beach = (cfg.sea_level_m - 1.0)..top;
    (1..=2).any(|ring| {
        let r = back.reach_m * ring as f32 / 2.0;
        (0..8).any(|k| {
            let a = (k as f32 + 0.5 * ring as f32) * std::f32::consts::TAU / 8.0;
            let n = (d + (east * a.cos() + north * a.sin()) * (r / cfg.radius_m)).normalize();
            beach.contains(&surface_altitude(cfg, n))
        })
    })
}

/// How far under a version 11 swamp's ground no cave opens, m (`swamps`
/// decision 3): a cave under a pool would drain it, as one under a river
/// would (`rivers::sealed_from`).
pub const SWAMP_SEAL_M: f32 = 6.0;

/// The swamp's patch field at a direction, in [0, 1]: where its open water
/// and its mud lie (`swamps` decision 3).
pub fn swamp_patch(cfg: &TerrainConfig, swamps: &Swamps, direction: Vec3) -> f32 {
    noise01(
        cfg.seed ^ SWAMP_PATCH_SALT,
        direction,
        cfg.scale_of(swamps.patch_m),
        3,
    )
}

// ---- The top block -----------------------------------------------------------

/// The material of a column's top cell: the reference's top-block rule, which
/// is where a biome becomes something a player can see.
pub fn top_material(cfg: &TerrainConfig, direction: Vec3, surface_m: f32) -> Material {
    // An ecumenopolis (design 23y): every top over the sea paved (a
    // river's water stands over its paved bed: the city's canals).
    if cfg.ecumenopolis.is_some() && surface_m >= cfg.sea_level_m {
        return Material::Stone;
    }
    let natural = natural_top(cfg, direction, surface_m);
    // A garden world's fields (design 23y): its grass tilled, nothing else.
    match cfg.farms.as_ref() {
        Some(farms)
            if matches!(
                natural,
                Material::Grass | Material::JungleGrass | Material::DryGrass
            ) && !in_river(cfg, direction)
                && farms.tilled(cfg, direction) =>
        {
            Material::Tilled
        }
        _ => natural,
    }
}

/// The top block the world grows at `direction`, before a farm tills it.
fn natural_top(cfg: &TerrainConfig, direction: Vec3, surface_m: f32) -> Material {
    let sea = cfg.sea_level_m;
    // The sea's cells (version 14, `ocean-environments` B24): a reef's rock,
    // a vent's basalt and mussel beds. `None` on every older version.
    if let Some(cell) = crate::ocean::cells::top(cfg, direction, surface_m) {
        return cell;
    }
    let latitude = direction.y.abs();
    let polar = latitude > cfg.polar_latitude;
    let cold = latitude > cfg.cold_latitude;
    let snow_line = if cold {
        cfg.snow_line_m * 0.5
    } else {
        cfg.snow_line_m
    };
    if surface_m > sea - cfg.beach_band_m && surface_m < sea + cfg.beach_band_m {
        return Material::Sand;
    }
    if surface_m < sea {
        return if surface_m > sea - 4.0 {
            Material::Sand
        } else {
            Material::Stone
        };
    }
    let biome = biome_at(cfg, direction, surface_m);
    // Version 15's mountain ground (`mountain-ground` decision 1).
    if biome == Biome::Mountains
        && let Some(mountains) = cfg.mountains.as_ref()
    {
        return mountains.top(cfg, direction, surface_m);
    }
    if biome == Biome::Mountains {
        return if surface_m > cfg.mountain_snowcap_elev_m {
            Material::Snow
        } else {
            Material::Stone
        };
    }
    // A rocky tree-line band first, snow on top of it: the natural order.
    // Tundra stays snowy at every elevation.
    if surface_m > cfg.stone_line_m {
        return Material::Snow;
    }
    if surface_m > snow_line && biome != Biome::Tundra {
        return Material::Stone;
    }
    if polar || (biome == Biome::Tundra && surface_m > snow_line) {
        return Material::Snow;
    }
    match (biome, cfg.strata_m) {
        // By height: a band of rock every `strata` metres, so it traces the
        // contours as the beds of a cut bank do.
        (Biome::Desert, Some(strata)) => {
            if (surface_m / strata).rem_euclid(1.0) < cfg.desert_rock_frac {
                Material::Rock
            } else {
                Material::Sand
            }
        }
        // Version 11: pools wherever the ground round them holds water, mud
        // in the patch field's wettest ground, moss between; and the coast's
        // lowest layer as version 10 has it.
        (Biome::Swamp, Some(_)) if cfg.swamps.is_some() => {
            let swamps = cfg.swamps.as_ref().expect("checked");
            let above_beach = surface_m - (sea + cfg.beach_band_m);
            let patch = swamp_patch(cfg, swamps, direction);
            let pool = above_beach < 1.0 || patch > swamps.pool_above;
            if pool && swamp_pool_held(cfg, direction, surface_m) {
                Material::Water
            } else if above_beach < 2.0 || patch > swamps.mud_above {
                Material::Dirt
            } else {
                Material::Grass
            }
        }
        // Standing water in a swamp's lowest layer, mud one above.
        (Biome::Swamp, Some(_)) => {
            let above_beach = surface_m - (sea + cfg.beach_band_m);
            // Version 8: a pool only where a rim holds it (design 13).
            if above_beach < 1.0 && crate::rivers::rimmed(cfg, direction, surface_m) {
                Material::Water
            } else if above_beach < 2.0 {
                Material::Dirt
            } else {
                Material::Grass
            }
        }
        // The reference's cheap latitude dither, which lays them in straight
        // east-west bands. Version 4 keeps it.
        (Biome::Desert | Biome::Swamp, None) => {
            let dither = (latitude * 977.0).fract();
            if biome == Biome::Desert {
                if dither < cfg.desert_rock_frac {
                    Material::Rock
                } else {
                    Material::Sand
                }
            } else if dither < 0.35 {
                Material::Dirt
            } else if dither > 0.80 {
                Material::Water
            } else {
                Material::Grass
            }
        }
        (Biome::Jungle, _) => Material::JungleGrass,
        (Biome::Tundra, _) => Material::Snow,
        (Biome::Fields, _) => Material::DryGrass,
        (Biome::Ocean | Biome::Beach | Biome::Mountains, _) => Material::Grass,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere(n: usize) -> impl Iterator<Item = Vec3> {
        let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        (0..n).map(move |i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let t = golden * i as f32;
            Vec3::new(r * t.cos(), y, r * t.sin())
        })
    }

    /// The share of `n` directions under the sea, and of each biome.
    fn census(cfg: &TerrainConfig, n: usize) -> (f32, [f32; 8]) {
        let (mut sea, mut biomes) = (0usize, [0usize; 8]);
        for d in sphere(n) {
            let h = surface_altitude(cfg, d);
            if h < cfg.sea_level_m {
                sea += 1;
            }
            biomes[biome_at(cfg, d, h) as usize] += 1;
        }
        (sea as f32 / n as f32, biomes.map(|b| b as f32 / n as f32))
    }

    /// The worlds' generators (`intro-cutscene` 23t) are carried by id, are
    /// never a save's version, and keep their ground: each is pinned by the
    /// digest of its top blocks, taken when it was made, and its character
    /// is held by its census.
    #[test]
    fn the_worlds_generators_are_carried_and_pinned() {
        for (id, cfg, top) in [
            (
                worlds::SEQUOIA_V1,
                TerrainConfig::SEQUOIA_V1,
                SEQUOIA_V1_TOP_DIGEST,
            ),
            (
                worlds::NECROMORIA_V1,
                TerrainConfig::NECROMORIA_V1,
                NECROMORIA_V1_TOP_DIGEST,
            ),
            (
                worlds::SOLARIA_V1,
                TerrainConfig::SOLARIA_V1,
                SOLARIA_V1_TOP_DIGEST,
            ),
            (
                worlds::METROPOLINE_V1,
                TerrainConfig::METROPOLINE_V1,
                METROPOLINE_V1_TOP_DIGEST,
            ),
        ] {
            assert_eq!(TerrainConfig::for_generator(id), Some(cfg));
            assert_eq!(TerrainConfig::for_version(id), None, "no save names {id}");
            assert_eq!(cfg.radius_m, 4_800.0, "v1 on the 4,800 m rung");
            assert_eq!(cfg.finest_level, 11);
            assert_eq!(top_digest(&cfg, 10_000), top, "generator {id}'s top blocks");
        }
        // The worlds at their own sizes (`intro-cutscene` 23x): v1's ground
        // config on the owner's radius and level, each its own id.
        for (id, cfg, v1, radius, level) in [
            (
                worlds::SEQUOIA_V2,
                TerrainConfig::SEQUOIA_V2,
                TerrainConfig::SEQUOIA_V1,
                7_200.0,
                12,
            ),
            (
                worlds::NECROMORIA_V2,
                TerrainConfig::NECROMORIA_V2,
                TerrainConfig::NECROMORIA_V1,
                3_600.0,
                11,
            ),
            (
                worlds::METROPOLINE_V2,
                TerrainConfig::METROPOLINE_V2,
                TerrainConfig::METROPOLINE_V1,
                9_600.0,
                12,
            ),
        ] {
            assert_eq!(TerrainConfig::for_generator(id), Some(cfg));
            assert_eq!(TerrainConfig::for_version(id), None, "no save names {id}");
            assert_eq!((cfg.radius_m, cfg.finest_level), (radius, level));
            assert_eq!(
                TerrainConfig {
                    radius_m: v1.radius_m,
                    finest_level: v1.finest_level,
                    ..cfg
                },
                v1,
                "generator {id} is v1 at another size"
            );
            assert_eq!(
                top_digest(&cfg, 2_000),
                V2_TOP_DIGESTS[(id / 1000 - 1) as usize]
            );
        }
        // Each world with its own flora (`intro-cutscene` 23y): the ground
        // of the id before it, cell for cell, and only its roster new.
        for (id, cfg, before, kit, n, digest) in [
            (
                worlds::SEQUOIA_V3,
                TerrainConfig::SEQUOIA_V3,
                TerrainConfig::SEQUOIA_V2,
                crate::flora_kit::FloraKit::Sequoia,
                2_000,
                V2_TOP_DIGESTS[0],
            ),
            (
                worlds::SOLARIA_V2,
                TerrainConfig::SOLARIA_V2,
                TerrainConfig::SOLARIA_V1,
                crate::flora_kit::FloraKit::Solaria,
                10_000,
                SOLARIA_V1_TOP_DIGEST,
            ),
        ] {
            assert_eq!(TerrainConfig::for_generator(id), Some(cfg));
            assert_eq!(TerrainConfig::for_version(id), None, "no save names {id}");
            assert_eq!(cfg.flora, kit);
            assert_eq!(
                TerrainConfig {
                    flora: before.flora,
                    trees: before.trees,
                    ..cfg
                },
                before,
                "generator {id} is the one before with its own flora"
            );
            assert_eq!(top_digest(&cfg, n), digest, "generator {id}'s top blocks");
        }
        for dead in [
            TerrainConfig::NECROMORIA_V1,
            TerrainConfig::NECROMORIA_V2,
            TerrainConfig::NECROMORIA_V3,
        ] {
            assert_eq!(dead.flora, crate::flora_kit::FloraKit::Barren);
        }
        // Metropoline v3 (design 23y): v2's ground with its cities, its top
        // blocks pinned under its own id.
        let v3 = TerrainConfig::METROPOLINE_V3;
        assert_eq!(
            TerrainConfig::for_generator(worlds::METROPOLINE_V3),
            Some(v3)
        );
        assert_eq!(TerrainConfig::for_version(worlds::METROPOLINE_V3), None);
        assert_eq!(
            TerrainConfig { cities: None, ..v3 },
            TerrainConfig::METROPOLINE_V2
        );
        assert!(v3.cities.is_some());
        assert_eq!(top_digest(&v3, 2_000), METROPOLINE_V3_TOP_DIGEST);
        // Metropoline v4, the ecumenopolis (design 23y): v2's ground, every
        // dry top paved, no flora, its tops pinned under its own id.
        let v4 = TerrainConfig::METROPOLINE_V4;
        assert_eq!(
            TerrainConfig::for_generator(worlds::METROPOLINE_V4),
            Some(v4)
        );
        assert_eq!(TerrainConfig::for_version(worlds::METROPOLINE_V4), None);
        assert_eq!(
            TerrainConfig {
                ecumenopolis: None,
                flora: TerrainConfig::METROPOLINE_V2.flora,
                trees: TerrainConfig::METROPOLINE_V2.trees,
                ..v4
            },
            TerrainConfig::METROPOLINE_V2
        );
        assert!(v4.cities.is_none() && v3.ecumenopolis.is_none());
        assert_eq!(v4.flora, crate::flora_kit::FloraKit::Barren);
        for d in sphere(2_000) {
            assert_eq!(
                surface_altitude(&v4, d),
                surface_altitude(&TerrainConfig::METROPOLINE_V2, d)
            );
            let surface = surface_altitude(&v4, d).floor();
            if surface >= v4.sea_level_m {
                assert_eq!(top_material(&v4, d, surface), Material::Stone, "paved");
            }
        }
        assert_eq!(top_digest(&v4, 2_000), METROPOLINE_V4_TOP_DIGEST);
        // Metropoline v5 (design 52): v4 with more sea, every dry top still
        // paved, its tops pinned under its own id.
        let v5 = TerrainConfig::METROPOLINE_V5;
        assert_eq!(
            TerrainConfig::for_generator(worlds::METROPOLINE_V5),
            Some(v5)
        );
        assert_eq!(TerrainConfig::for_version(worlds::METROPOLINE_V5), None);
        assert_eq!(
            TerrainConfig {
                land_bias: v4.land_bias,
                ..v5
            },
            v4
        );
        let (sea4, _) = census(&v4, 4_000);
        let (sea5, _) = census(&v5, 4_000);
        assert!(sea4 < 0.35 && (0.40..0.55).contains(&sea5), "{sea4} {sea5}");
        for d in sphere(2_000) {
            let surface = surface_altitude(&v5, d).floor();
            if surface >= v5.sea_level_m {
                assert_eq!(top_material(&v5, d, surface), Material::Stone, "paved");
            }
        }
        assert_eq!(top_digest(&v5, 2_000), METROPOLINE_V5_TOP_DIGEST);
        // Solaria v4 (design 54): v3 with its meadows' shade, nothing in the
        // ground moved (`farms::tests` pins its top blocks to v3's digest,
        // `meadows::tests` its shade); only it has meadows.
        let s4 = TerrainConfig::SOLARIA_V4;
        assert_eq!(TerrainConfig::for_generator(worlds::SOLARIA_V4), Some(s4));
        assert_eq!(TerrainConfig::for_version(worlds::SOLARIA_V4), None);
        assert_eq!(
            TerrainConfig {
                meadows: None,
                ..s4
            },
            TerrainConfig::SOLARIA_V3
        );
        for id in worlds::ALL {
            let cfg = TerrainConfig::for_generator(id).unwrap();
            assert_eq!(
                cfg.meadows.is_some(),
                id == worlds::SOLARIA_V4 || id == worlds::SOLARIA_V5,
                "{id}"
            );
            assert_eq!(
                cfg.forest_edge.is_some(),
                id == worlds::SEQUOIA_V4 || id == worlds::SOLARIA_V5,
                "{id}"
            );
        }
        for v in 4..=crate::terrain::GENERATOR_VERSION {
            assert!(TerrainConfig::for_version(v).is_none_or(|c| c.cities.is_none()));
            assert!(TerrainConfig::for_version(v).is_none_or(|c| c.ecumenopolis.is_none()));
            assert!(TerrainConfig::for_version(v).is_none_or(|c| c.meadows.is_none()));
            assert!(TerrainConfig::for_version(v).is_none_or(|c| c.forest_edge.is_none()));
            if let Some(cfg) = TerrainConfig::for_version(v) {
                assert_eq!(cfg.flora, crate::flora_kit::FloraKit::Tenebris);
            }
            assert_eq!(
                TerrainConfig::for_generator(v),
                TerrainConfig::for_version(v)
            );
        }
        let (tenebris_sea, _) = census(&TerrainConfig::TENEBRIS, 10_000);
        let (sea, b) = census(&TerrainConfig::SEQUOIA_V1, 10_000);
        assert!(sea > tenebris_sea + 0.1, "Sequoia an archipelago: {sea}");
        assert!(b[Biome::Desert as usize] < 0.01, "few deserts: {b:?}");
        let (sea, b) = census(&TerrainConfig::NECROMORIA_V1, 10_000);
        assert_eq!(sea, 0.0, "no water stands on Necromoria");
        let n = TerrainConfig::NECROMORIA_V1;
        assert!(
            sphere(4_000).all(|d| {
                let h = surface_altitude(&n, d);
                !matches!(
                    top_material(&n, d, h),
                    Material::Sand | Material::Grass | Material::DryGrass | Material::JungleGrass
                )
            }),
            "no sand or grass for anything to stand on"
        );
        assert!(
            b[Biome::Desert as usize] + b[Biome::Mountains as usize] > 0.999,
            "only waste and bare mountain: {b:?}"
        );
        let (_, b) = census(&TerrainConfig::SOLARIA_V1, 10_000);
        assert!(
            b[Biome::Fields as usize] + b[Biome::Jungle as usize] > 0.4,
            "Solaria green: {b:?}"
        );
        let (_, b) = census(&TerrainConfig::METROPOLINE_V1, 10_000);
        assert!(
            b[Biome::Fields as usize] > 0.4,
            "plains for the city: {b:?}"
        );
    }

    /// Necromoria v3 (`intro-cutscene` 23y): v2's world, carried by its own
    /// id, with regolith tops over basalt and craters pressed in: bowls
    /// below v2's ground, rims above it, and still no water.
    #[test]
    fn necromoria_v3_is_v2_cratered_under_regolith() {
        let (v2, v3) = (TerrainConfig::NECROMORIA_V2, TerrainConfig::NECROMORIA_V3);
        assert_eq!(
            TerrainConfig::for_generator(worlds::NECROMORIA_V3),
            Some(v3)
        );
        assert_eq!(TerrainConfig::for_version(worlds::NECROMORIA_V3), None);
        assert_eq!(
            (v3.radius_m, v3.finest_level),
            (v2.radius_m, v2.finest_level)
        );
        let (mut lower, mut higher) = (0, 0);
        for d in sphere(20_000) {
            let (a, b) = (surface_altitude(&v2, d), surface_altitude(&v3, d));
            lower += usize::from(b < a - 0.5);
            higher += usize::from(b > a + 0.1);
        }
        assert!(lower > 200 && higher > 100, "bowls {lower}, rims {higher}");
        let (sea, _) = census(&v3, 10_000);
        assert_eq!(sea, 0.0, "no water stands on Necromoria");
        let sand = sphere(4_000)
            .filter(|&d| top_material(&v3, d, surface_altitude(&v3, d)) == Material::Sand)
            .count();
        assert!(sand > 2_000, "regolith tops: {sand} of 4000");
        assert_eq!(top_digest(&v3, 2_000), NECROMORIA_V3_TOP_DIGEST);
    }

    const NECROMORIA_V3_TOP_DIGEST: u64 = 6043688547437729454;

    const SEQUOIA_V1_TOP_DIGEST: u64 = 2427722809062089094;
    const NECROMORIA_V1_TOP_DIGEST: u64 = 14653237028623058670;
    const SOLARIA_V1_TOP_DIGEST: u64 = 4112911950590945568;
    const METROPOLINE_V1_TOP_DIGEST: u64 = 6646068010921166567;
    const METROPOLINE_V3_TOP_DIGEST: u64 = 7968298259067067603;
    const METROPOLINE_V4_TOP_DIGEST: u64 = 3507886814333180299;
    const METROPOLINE_V5_TOP_DIGEST: u64 = 460444293458729589;
    /// The v2 worlds' top blocks over 2,000 directions, by world number
    /// (Sequoia, Necromoria, Solaria, which has no v2, Metropoline).
    const V2_TOP_DIGESTS: [u64; 4] = [
        8160964525983918284,
        7403975092147546231,
        0,
        7968298259067067603,
    ];

    /// A digest of what a config makes of the sphere: every altitude, bit for
    /// bit, and every biome, over `n` spread directions.
    fn digest(cfg: &TerrainConfig, n: usize) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut fold = |value: u64| {
            for byte in value.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        for d in sphere(n) {
            let h = surface_altitude(cfg, d);
            fold(u64::from(h.to_bits()));
            fold(biome_at(cfg, d, h) as u64);
        }
        hash
    }

    /// Generator version 4 makes the land and the biomes every world before
    /// `bigger-biomes` was made with, altitude for altitude and biome for
    /// biome on 10,000 directions: the digest was taken when the table was
    /// added, with version 4 the one config there had been, copied verbatim.
    /// A save of version 4 opens on this ground whatever the newest version
    /// is (survey B3), and this fails if anything moves it.
    #[test]
    fn version_4_makes_the_ground_every_old_world_was_made_on() {
        let v4 = TerrainConfig::for_version(4).expect("version 4 is carried");
        assert_eq!(v4, TerrainConfig::TENEBRIS_V4);
        assert_eq!(digest(&v4, 10_000), VERSION_4_DIGEST);
    }

    /// A version the build does not carry has no config, so a save naming it
    /// is refused rather than opened on some other ground.
    #[test]
    fn an_unknown_generator_version_has_no_config() {
        for version in [0, 1, 2, 3, 99, u32::MAX] {
            assert_eq!(TerrainConfig::for_version(version), None, "{version}");
        }
        assert!(TerrainConfig::for_version(crate::terrain::GENERATOR_VERSION).is_some());
    }

    /// The digest of version 4's ground on 10,000 directions.
    ///
    /// The digest differs with the platform's maths library, not with the
    /// ground (`terrain` spec, "The generator is versioned"): the value
    /// pinned in `69cf22a` was taken in the cloud container (x86_64 Linux),
    /// and macOS has given the other value since that very commit, on
    /// aarch64 and on x86_64 alike. Every altitude, biome and top
    /// block of the 10,000 samples is byte for byte what `69cf22a` and
    /// `792a6f0` made on the Mac (measured 2026-11-16). The top blocks
    /// agree on every platform.
    #[cfg(target_os = "macos")]
    const VERSION_4_DIGEST: u64 = 7_957_956_841_201_382_435;
    #[cfg(not(target_os = "macos"))]
    const VERSION_4_DIGEST: u64 = 12_573_173_393_310_104_260;

    /// The digest of the top block a column of `cfg` shows, on `n`
    /// directions: the surface as the column floors it, and what it is.
    fn top_digest(cfg: &TerrainConfig, n: usize) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for d in sphere(n) {
            let surface = surface_altitude(cfg, d).floor();
            let top = top_material(cfg, d, surface) as u64;
            for byte in (u64::from(surface.to_bits()) ^ (top << 32)).to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        hash
    }

    /// Version 4's top blocks, the desert's rock bands along the latitude
    /// included, are every old world's: taken before version 5's rock moved
    /// onto the contours (`bigger-biomes` decision 7), and this fails if
    /// anything moves them.
    #[test]
    fn version_4_keeps_its_top_blocks() {
        assert_eq!(
            top_digest(&TerrainConfig::TENEBRIS_V4, 10_000),
            VERSION_4_TOP_DIGEST
        );
    }

    /// The digest of version 4's top blocks on 10,000 directions.
    const VERSION_4_TOP_DIGEST: u64 = 3_219_747_905_282_479_865;

    /// Version 5's ground, biomes and top blocks, as every world made on it
    /// was: taken before version 6 landed (CLAUDE.md, "Saved games survive
    /// every change"), and this fails if anything moves them.
    #[test]
    fn version_5_makes_the_ground_its_worlds_were_made_on() {
        let v5 = TerrainConfig::for_version(5).expect("version 5 is carried");
        assert_eq!(v5, TerrainConfig::TENEBRIS_V5);
        assert_eq!(digest(&v5, 10_000), VERSION_5_DIGEST);
        assert_eq!(top_digest(&v5, 10_000), VERSION_5_TOP_DIGEST);
    }

    /// The digests of version 5's ground and top blocks on 10,000 directions.
    /// The ground digest differs by platform as version 4's does: `792a6f0`
    /// pinned the Linux value, and the Mac has made the other since that
    /// commit, sample for sample the same ground (measured 2026-11-16).
    #[cfg(target_os = "macos")]
    const VERSION_5_DIGEST: u64 = 10_767_986_828_596_518_258;
    #[cfg(not(target_os = "macos"))]
    const VERSION_5_DIGEST: u64 = 17_903_191_863_826_077_473;
    const VERSION_5_TOP_DIGEST: u64 = 13_661_571_992_430_582_298;

    /// Version 6's ground, biomes and top blocks, as every world made on it
    /// was: taken before version 7 landed (`ocean-environments` B10), and
    /// this fails if anything moves them.
    #[test]
    fn version_6_makes_the_ground_its_worlds_were_made_on() {
        let v6 = TerrainConfig::for_version(6).expect("version 6 is carried");
        assert_eq!(v6, TerrainConfig::TENEBRIS_V6);
        assert_eq!(v6.ocean, None);
        assert_eq!(digest(&v6, 10_000), VERSION_6_DIGEST);
        assert_eq!(top_digest(&v6, 10_000), VERSION_6_TOP_DIGEST);
    }

    /// The digests of version 6's ground and top blocks on 10,000 directions,
    /// taken on the M4 Max Mac (2026-11-15).
    /// Version 11 is version 10 with rivers that never run uphill
    /// (`river-downhill`), and a new world is made on it.
    #[test]
    fn version_11_is_version_10_with_downhill_rivers() {
        let v11 = TerrainConfig::for_version(11).expect("version 11 is carried");
        assert_eq!(v11, TerrainConfig::TENEBRIS_V11);
        assert_eq!(
            TerrainConfig {
                rivers: Some(crate::rivers::RiverSettings::V8),
                ..v11
            },
            TerrainConfig::TENEBRIS_V10
        );
        assert!(v11.rivers.is_some_and(|r| r.downhill));
        assert!(
            !TerrainConfig::TENEBRIS_V10
                .rivers
                .is_some_and(|r| r.downhill)
        );
    }

    /// The ground digest differs by platform: the Mac's and the Linux
    /// container's, measured 2026-11-15 (`flora-v2` design 12.1). The split
    /// is the operating system's maths library, not the processor: an
    /// x86_64 build on the Mac gives the Mac's value (2026-11-16). The top
    /// blocks agree on both.
    #[cfg(target_os = "macos")]
    const VERSION_6_DIGEST: u64 = 1_195_572_018_390_891_724;
    #[cfg(not(target_os = "macos"))]
    const VERSION_6_DIGEST: u64 = 10_265_201_514_255_625_508;
    const VERSION_6_TOP_DIGEST: u64 = 2_881_052_872_441_172_356;

    /// Version 7's ground (the trench carved) and top blocks, pinned as it
    /// lands so its worlds keep it.
    #[test]
    fn version_7_makes_the_ground_its_worlds_are_made_on() {
        let v7 = TerrainConfig::for_version(7).expect("version 7 is carried");
        assert_eq!(v7, TerrainConfig::TENEBRIS_V7);
        assert_eq!(digest(&v7, 10_000), VERSION_7_DIGEST);
        assert_eq!(top_digest(&v7, 10_000), VERSION_7_TOP_DIGEST);
        // Version 7 moves nothing above the sea: its land is version 6's.
        let v6 = TerrainConfig::TENEBRIS_V6;
        for d in sphere(10_000) {
            let h6 = surface_altitude(&v6, d);
            if h6 >= v6.sea_level_m - 60.0 {
                assert_eq!(surface_altitude(&v7, d).to_bits(), h6.to_bits(), "{d}");
            }
        }
    }

    /// Version 8's ground (the rivers carved, the marsh's pools rimmed) and
    /// top blocks, pinned as it lands; above the rivers' banks and off the
    /// marsh it is version 7's.
    #[test]
    fn version_8_makes_the_ground_its_worlds_are_made_on() {
        let v8 = TerrainConfig::for_version(8).expect("version 8 is carried");
        assert_eq!(v8, TerrainConfig::TENEBRIS_V8);
        assert_eq!(digest(&v8, 10_000), VERSION_8_DIGEST);
        assert_eq!(top_digest(&v8, 10_000), VERSION_8_TOP_DIGEST);
        let v7 = TerrainConfig::TENEBRIS_V7;
        let (mut same, mut moved, mut rivered) = (0, 0, 0);
        for d in sphere(10_000) {
            let h7 = surface_altitude(&v7, d);
            if h7 < v7.sea_level_m - 1.0 {
                continue;
            }
            // A river, its banks and its levee (`water-flow` E16).
            let near_river = crate::rivers::sealed_from(&v8, d).is_some();
            let channel = river_channel(&v7, d) > v7.river_threshold;
            rivered += usize::from(near_river);
            if !near_river && !channel {
                assert_eq!(surface_altitude(&v8, d).to_bits(), h7.to_bits(), "{d}");
                same += 1;
            } else {
                moved += 1;
            }
        }
        eprintln!(
            "version 8 against 7 on land: {same} the same, {moved} by a river ({rivered} by version 8's)"
        );
    }

    /// Version 9 (`ocean-environments` B15) is version 8 with the sea's reef
    /// rule mended, and the reef is pieces, not ground: its altitudes,
    /// biomes and top blocks are version 8's, digest for digest, pinned on
    /// its own constants so a later change to either version shows.
    #[test]
    fn version_9_makes_the_ground_its_worlds_are_made_on() {
        let v9 = TerrainConfig::for_version(9).expect("version 9 is carried");
        assert_eq!(v9, TerrainConfig::TENEBRIS_V9);
        assert_eq!(digest(&v9, 10_000), VERSION_9_DIGEST);
        assert_eq!(top_digest(&v9, 10_000), VERSION_9_TOP_DIGEST);
        assert_eq!(VERSION_9_DIGEST, VERSION_8_DIGEST);
        assert_eq!(VERSION_9_TOP_DIGEST, VERSION_8_TOP_DIGEST);
    }

    /// Version 10 (`flora-v2` design 12) is version 9's ground with M13's
    /// forests: its heights, biomes and top blocks are version 9's, digest for
    /// digest (compared live, so on every target), and only its tree table
    /// differs (`flora::tests::every_version_keeps_where_its_trees_stand`).
    #[test]
    fn version_10_is_version_9_s_ground_with_m13_s_trees() {
        let v10 = TerrainConfig::for_version(10).expect("version 10 is carried");
        assert_eq!(v10, TerrainConfig::TENEBRIS_V10);
        let v9 = TerrainConfig::TENEBRIS_V9;
        assert_eq!(digest(&v10, 10_000), VERSION_9_DIGEST);
        assert_eq!(top_digest(&v10, 10_000), VERSION_9_TOP_DIGEST);
        assert_eq!(digest(&v10, 10_000), digest(&v9, 10_000));
        assert_eq!(
            TerrainConfig {
                trees: v9.trees,
                ore: None,
                ..v10
            },
            v9
        );
        assert_eq!(v9.trees, crate::flora::TreeTable::V4);
        assert_eq!(v10.trees, crate::flora::TreeTable::V10);
        assert_eq!(v9.ore, None, "version 9 grows no ore");
        assert_eq!(v10.ore, Some(crate::ore::OreVeins::V10));
    }

    /// Version 12 (`swamps`) is version 11's ground with its swamps: every
    /// altitude is version 11's bit for bit, every version 11 swamp is still
    /// one, and a cell that is not a swamp in version 12 has version 11's
    /// biome and top block. Only `swamps` differs in the config.
    #[test]
    fn version_12_is_version_11_s_ground_with_its_swamps() {
        let v12 = TerrainConfig::for_version(12).expect("version 12 is carried");
        assert_eq!(v12, TerrainConfig::TENEBRIS_V12);
        assert_eq!(
            TerrainConfig {
                sea_cells: None,
                ..TerrainConfig::TENEBRIS_V14
            },
            v12,
            "version 14 is 12 with the sea's cells"
        );
        let v11 = TerrainConfig::TENEBRIS_V11;
        assert_eq!(v12.climate_ground(), v11);
        assert_eq!(v11.swamps, None, "version 11 has no swamps rule");
        let (mut swamps, mut kept) = (0usize, 0usize);
        for d in sphere(60_000) {
            let h = surface_altitude(&v12, d);
            assert_eq!(h.to_bits(), surface_altitude(&v11, d).to_bits(), "{d}");
            let (b11, b12) = (biome_at(&v11, d, h), biome_at(&v12, d, h));
            if b11 == Biome::Swamp {
                assert_eq!(b12, Biome::Swamp, "a version 11 swamp at {d}");
                kept += 1;
            }
            if b12 == Biome::Swamp {
                swamps += 1;
            } else {
                assert_eq!(b12, b11, "{d}");
                // The top block reads the biome at the floored surface,
                // which can be a swamp where the surface itself is not.
                let f = h.floor();
                if biome_at(&v12, d, f) != Biome::Swamp {
                    assert_eq!(top_material(&v12, d, f), top_material(&v11, d, f), "{d}");
                }
            }
        }
        assert!(kept > 50, "only {kept} version 11 swamp samples");
        assert!(swamps > kept * 3, "{swamps} swamp samples against {kept}");
    }

    /// The swamps are several percent of the land (the owner: "the swamps do
    /// need to be on this planet"): between 4% and 9% on the shipped seed and
    /// two others, none of it in the cold band, where version 10 had under
    /// 2% (`swamps` design, "Measured": 1.19% against 6.57%).
    #[test]
    fn swamps_hold_several_percent_of_the_land() {
        let mut failures = Vec::new();
        for seed in [TerrainConfig::TENEBRIS.seed, 1, 0xB10E_5EED] {
            for version in [11, 12] {
                let cfg = TerrainConfig {
                    seed,
                    ..TerrainConfig::for_version(version).unwrap()
                };
                let (mut land, mut swamp) = (0usize, 0usize);
                for d in sphere(100_000) {
                    let h = surface_altitude(&cfg, d);
                    let b = biome_at(&cfg, d, h);
                    if b == Biome::Ocean {
                        continue;
                    }
                    land += 1;
                    if b == Biome::Swamp {
                        swamp += 1;
                        assert!(d.y.abs() <= cfg.cold_latitude, "a swamp in the cold at {d}");
                    }
                }
                let share = swamp as f32 / land as f32;
                let band = if version == 12 {
                    0.04..=0.09
                } else {
                    0.0..=0.02
                };
                eprintln!(
                    "seed {seed:#x} version {version}: swamp {:.2}% of the land",
                    share * 100.0
                );
                if !band.contains(&share) {
                    failures.push(format!(
                        "seed {seed:#x} version {version}: swamp {:.2}%",
                        share * 100.0
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    /// Swamp pools and rivers are fresh water at any height, the open sea is
    /// not (`fishing-anywhere` design 6, owner: "swamps, lakes and rivers
    /// should all be fresh water").
    #[test]
    fn swamps_and_rivers_are_fresh_and_the_sea_is_not() {
        let cfg = TerrainConfig::TENEBRIS;
        let (mut pools, mut low_pools, mut rivers, mut sea) = (0, 0, 0, 0);
        let (mut river_low, mut river_shallow) = (0, 0);
        for d in sphere(200_000) {
            let h = surface_altitude(&cfg, d);
            let biome = biome_at(&cfg, d, h);
            // A river's bed may be cut below the sea's line; its water is
            // still a river's.
            if biome == Biome::Ocean && !crate::rivers::floods(&cfg, d) {
                assert!(!fresh_water_at(&cfg, d), "open sea counted fresh at {d}");
                sea += 1;
            } else if biome == Biome::Swamp && top_material(&cfg, d, h) == Material::Water {
                if crate::settlement::ground::top(&cfg, d).is_none() {
                    assert!(fresh_water_at(&cfg, d), "a swamp pool counted sea at {d}");
                    pools += 1;
                    if h.floor() + 1.0 - cfg.sea_level_m < 0.6 {
                        low_pools += 1;
                    }
                }
            } else if crate::rivers::floods(&cfg, d)
                && crate::settlement::ground::top(&cfg, d).is_none()
            {
                assert!(fresh_water_at(&cfg, d), "a river counted sea at {d}");
                rivers += 1;
                // MEASUREMENT (design 6): the river's top over the sea, and
                // its depth over its bed.
                let w = crate::rivers::water(&cfg, d);
                if let (Some(first), Some(last)) = (w.first(), w.last()) {
                    let top = last.0 as f32 - cfg.sea_level_m;
                    let depth = (last.0 - first.0 + 1) as f32;
                    if top < 0.6 {
                        river_low += 1;
                    }
                    if depth < 1.2 {
                        river_shallow += 1;
                    }
                }
            }
        }
        assert!(
            pools > 0 && rivers > 0 && sea > 0,
            "pools {pools}, rivers {rivers}, sea {sea}"
        );
        // The catch and the schools judge fresh water by its height
        // (`fish::is_fresh`, `fish::fresh_top`): every pool and river the
        // generator makes must stand over that line, or they call it sea.
        assert_eq!(
            low_pools + river_low,
            0,
            "fresh water at the sea's line: the catch would count it as sea"
        );
        // The pools the old height rule called sea (under 0.6 m over it).
        eprintln!(
            "swamp pools {pools} ({low_pools} at the sea's line), river cells {rivers} ({river_low} at the sea's line, {river_shallow} one layer deep), sea {sea}"
        );
    }

    /// A version 12 swamp is moss, pools and mud (`swamps` decision 3): every
    /// pool is held (no ground 2.9 m round it is lower), moss is the most of
    /// it and stands the willows, and there is open water and mud in it.
    #[test]
    fn a_swamp_is_moss_pools_and_mud() {
        let cfg = TerrainConfig::TENEBRIS_V12;
        let mut tops = std::collections::BTreeMap::<u16, usize>::new();
        for d in sphere(200_000) {
            let h = surface_altitude(&cfg, d);
            if biome_at(&cfg, d, h) != Biome::Swamp {
                continue;
            }
            let top = top_material(&cfg, d, h.floor());
            if top == Material::Water {
                assert!(
                    swamp_pool_held(&cfg, d, h.floor())
                        && crate::rivers::rimmed(&cfg, d, h.floor()),
                    "a pool spills at {d}"
                );
            }
            *tops.entry(top as u16).or_default() += 1;
        }
        let all = tops.values().sum::<usize>().max(1) as f32;
        let share = |m: Material| tops.get(&(m as u16)).copied().unwrap_or(0) as f32 / all;
        let (moss, water, mud) = (
            share(Material::Grass),
            share(Material::Water),
            share(Material::Dirt),
        );
        let measured = format!(
            "moss {:.0}%, water {:.0}%, mud {:.0}% of {all} swamp samples",
            moss * 100.0,
            water * 100.0,
            mud * 100.0
        );
        assert!(
            (moss + water + mud - 1.0).abs() < 1e-6,
            "other tops: {tops:?}"
        );
        assert!(moss > 0.45 && moss > water && moss > mud, "{measured}");
        assert!((0.08..=0.3).contains(&water), "{measured}");
        assert!((0.1..=0.35).contains(&mud), "{measured}");
    }

    /// Version 12's ground and top blocks, as every world made on it was:
    /// taken before version 14 landed (CLAUDE.md, "Saved games survive
    /// every change"; `ocean-environments` B24), and this fails if anything
    /// moves them. The ground digest is the Linux container's (the Mac's
    /// maths library gives another, as for versions 4 to 9); on the Mac it is
    /// held to version 11's ground live. The top blocks agree on both.
    #[test]
    fn version_12_makes_the_ground_its_worlds_are_made_on() {
        let v12 = TerrainConfig::for_version(12).expect("version 12 is carried");
        assert_eq!(v12, TerrainConfig::TENEBRIS_V12);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(digest(&v12, 10_000), VERSION_12_DIGEST);
        assert_eq!(top_digest(&v12, 10_000), VERSION_12_TOP_DIGEST);
    }

    #[cfg(not(target_os = "macos"))]
    const VERSION_12_DIGEST: u64 = 3_631_865_128_439_293_125;
    const VERSION_12_TOP_DIGEST: u64 = 18_195_140_677_291_593_827;

    /// Version 14 (`ocean-environments` B24) is version 12's ground with the
    /// sea's cells: every altitude and biome is version 12's (the ground
    /// digest is version 12's), and a top block differs only where
    /// `ocean::cells::top` makes a reef's rock, a vent's basalt or a mussel
    /// bed. Only `sea_cells` differs in the config.
    #[test]
    fn version_14_is_version_12_s_ground_with_the_sea_s_cells() {
        let v14 = TerrainConfig::for_version(14).expect("version 14 is carried");
        assert_eq!(v14, TerrainConfig::TENEBRIS_V14);
        assert_eq!(TerrainConfig::for_version(13), None, "13 was never shipped");
        assert_eq!(TerrainConfig::for_version(13), None, "13 was never shipped");
        let v12 = TerrainConfig::TENEBRIS_V12;
        assert_eq!(
            TerrainConfig {
                sea_cells: None,
                ..v14
            },
            v12
        );
        assert_eq!(digest(&v14, 10_000), digest(&v12, 10_000));
        let mut cells = 0;
        for d in sphere(60_000) {
            let f = surface_altitude(&v14, d).floor();
            let (t12, t14) = (top_material(&v12, d, f), top_material(&v14, d, f));
            match crate::ocean::cells::top(&v14, d, f) {
                Some(cell) => {
                    assert_eq!(t14, cell, "{d}");
                    assert!(f < v14.sea_level_m, "a sea cell on land at {d}");
                    cells += 1;
                }
                None => assert_eq!(t14, t12, "{d}"),
            }
        }
        assert!(cells > 0, "no sea cell in the sample");
    }

    /// Version 14's top blocks, as every world made on it was: taken before
    /// version 15 landed (CLAUDE.md, "Saved games survive every change";
    /// `mountain-ground`). Its ground is version 12's, pinned above.
    #[test]
    fn version_14_keeps_its_top_blocks() {
        let v14 = TerrainConfig::for_version(14).expect("version 14 is carried");
        assert_eq!(v14, TerrainConfig::TENEBRIS_V14);
        assert_eq!(top_digest(&v14, 10_000), VERSION_14_TOP_DIGEST);
    }

    const VERSION_14_TOP_DIGEST: u64 = 7_410_970_454_387_630_886;

    /// Version 15's top blocks, as every world made on it was: taken before
    /// version 16 landed (CLAUDE.md, "Saved games survive every change";
    /// `ocean-environments` B30). Its ground is version 14's, which is
    /// version 12's, pinned above. The sea's places are pinned beside it,
    /// since version 16 moves where a reef is and not the ground.
    #[test]
    fn version_15_keeps_its_top_blocks_and_its_sea_places() {
        let v15 = TerrainConfig::for_version(15).expect("version 15 is carried");
        assert_eq!(v15, TerrainConfig::TENEBRIS_V15);
        assert_eq!(top_digest(&v15, 10_000), VERSION_15_TOP_DIGEST);
        assert_eq!(place_digest(&v15, 100_000), VERSION_15_PLACE_DIGEST);
    }

    const VERSION_15_TOP_DIGEST: u64 = 9_523_269_409_351_000_090;
    const VERSION_15_PLACE_DIGEST: u64 = 7_421_527_681_910_999_136;

    /// Version 16 (`ocean-environments` B30) is version 15's ground with
    /// more reef: every altitude and biome is version 15's, only `ocean` and
    /// `sea_cells` differ in the config, a place moves only to a reef (from
    /// kelp, the coast or the open sea), and a top differs only on a reef of
    /// either version. A new world is made on 16.
    #[test]
    fn version_16_is_version_15_s_ground_with_more_reef() {
        use crate::fauna::Environment;
        let v16 = TerrainConfig::for_version(16).expect("version 16 is carried");
        assert_eq!(v16, TerrainConfig::TENEBRIS_V16);
        let v15 = TerrainConfig::TENEBRIS_V15;
        assert_eq!(
            TerrainConfig {
                ocean: v15.ocean,
                sea_cells: v15.sea_cells,
                ..v16
            },
            v15
        );
        assert_eq!(digest(&v16, 10_000), digest(&v15, 10_000));
        let (mut sea, mut reef15, mut reef16) = (0usize, 0usize, 0usize);
        for d in sphere(40_000) {
            let f = surface_altitude(&v16, d).floor();
            let (p15, p16) = (
                crate::ocean::places::environment_at(&v15, d, f),
                crate::ocean::places::environment_at(&v16, d, f),
            );
            if p15 != p16 {
                assert_eq!(p16, Some(Environment::Reef), "{d}: {p15:?} to {p16:?}");
                assert!(
                    matches!(
                        p15,
                        Some(Environment::Kelp | Environment::Coast | Environment::Open)
                    ),
                    "{d}: {p15:?}"
                );
            }
            if p15 != Some(Environment::Reef) && p16 != Some(Environment::Reef) {
                assert_eq!(top_material(&v16, d, f), top_material(&v15, d, f), "{d}");
            }
            if p15.is_some() {
                sea += 1;
                reef15 += usize::from(p15 == Some(Environment::Reef));
                reef16 += usize::from(p16 == Some(Environment::Reef));
            }
        }
        // Measured on 400,000 directions (B30): 0.23% on 15, 9.7% on 16.
        let share = |n: usize| n as f32 / sea as f32;
        assert!(share(reef15) < 0.01, "version 15's reef {}", share(reef15));
        assert!(
            (0.08..0.12).contains(&share(reef16)),
            "version 16's reef {}",
            share(reef16)
        );
    }

    /// Version 16's ground, biomes, top blocks and sea places, as every
    /// world made on it was: taken before version 17 landed (CLAUDE.md,
    /// "Saved games survive every change"; `rivers-reach-the-sea`). Its
    /// heights are version 12's, pinned above on each platform; the land
    /// digest, on 200,000 directions, crosses its rivers' valleys and was
    /// taken in the Linux container (the Mac's is the owner's to take).
    #[test]
    fn version_16_keeps_its_ground() {
        let v16 = TerrainConfig::for_version(16).expect("version 16 is carried");
        assert_eq!(v16, TerrainConfig::TENEBRIS_V16);
        assert_eq!(v16.rivers, Some(crate::rivers::RiverSettings::V11));
        // The Linux container's ground digest, as version 12's (the Mac's
        // maths library gives another).
        #[cfg(not(target_os = "macos"))]
        assert_eq!(digest(&v16, 10_000), VERSION_12_DIGEST);
        assert_eq!(top_digest(&v16, 10_000), VERSION_16_TOP_DIGEST);
        assert_eq!(place_digest(&v16, 100_000), VERSION_16_PLACE_DIGEST);
        if cfg!(not(target_os = "macos")) {
            assert_eq!(land_digest(&v16, 200_000), VERSION_16_LAND_DIGEST);
        }
    }

    /// Prints version 16's digests, for pinning them. Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn print_version_16_digests() {
        let v16 = TerrainConfig::TENEBRIS_V16;
        println!(
            "V16 top {} place {} land {}",
            top_digest(&v16, 10_000),
            place_digest(&v16, 100_000),
            land_digest(&v16, 200_000)
        );
    }

    const VERSION_16_TOP_DIGEST: u64 = 169_756_825_224_305_026;
    const VERSION_16_PLACE_DIGEST: u64 = 16_637_929_680_886_965_120;
    const VERSION_16_LAND_DIGEST: u64 = 10_882_176_884_495_835_473;

    /// Prints version 17's digests, for pinning them. Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn print_version_17_digests() {
        let v17 = TerrainConfig::TENEBRIS_V17;
        println!(
            "V17 top {} place {} land {}",
            top_digest(&v17, 10_000),
            place_digest(&v17, 100_000),
            land_digest(&v17, 200_000)
        );
    }

    /// Version 17 (`rivers-reach-the-sea`) is version 16 with its rivers
    /// taken to the sea: only `rivers` differs in the config; a new world is
    /// made on 17; its climate and its sites read version 16's ground; and
    /// off its rivers' and version 16's valleys every altitude, biome and
    /// top block is version 16's.
    #[test]
    fn version_17_is_version_16_off_its_rivers() {
        let v17 = TerrainConfig::for_version(17).expect("version 17 is carried");
        assert_eq!(v17, TerrainConfig::TENEBRIS_V17);
        let v16 = TerrainConfig::TENEBRIS_V16;
        assert_eq!(
            TerrainConfig {
                rivers: v16.rivers,
                ..v17
            },
            v16
        );
        assert_eq!(v17.climate_ground(), v16.climate_ground());
        assert_eq!(v17.site_ground(), v16.site_ground());
        let (mut off, mut moved) = (0usize, 0usize);
        for d in sphere(100_000) {
            // A swamp reads a river 40 m off (`Swamps::river_m`).
            if crate::rivers::near(&v17, d, 60.0) || crate::rivers::near(&v16, d, 60.0) {
                moved += usize::from(surface_altitude(&v17, d) != surface_altitude(&v16, d));
                continue;
            }
            off += 1;
            let (h17, h16) = (surface_altitude(&v17, d), surface_altitude(&v16, d));
            assert_eq!(h17.to_bits(), h16.to_bits(), "{d}");
            assert_eq!(biome_at(&v17, d, h17), biome_at(&v16, d, h16), "{d}");
            assert_eq!(
                top_material(&v17, d, h17.floor()),
                top_material(&v16, d, h16.floor()),
                "{d}"
            );
        }
        assert!(off > 80_000, "{off} samples off the rivers");
        assert!(moved > 0, "version 17 moves some ground by its rivers");
        eprintln!("version 17: {moved} of 100,000 directions moved, all by a river");
    }

    /// Version 17's ground, top blocks and sea places, as every world made on
    /// it was: taken before version 18 landed (CLAUDE.md, "Saved games
    /// survive every change"; `rivers-reach-the-sea` design 10.5). The land
    /// digest crosses its rivers' valleys; it was taken on the Mac (M4 Max),
    /// whose maths library gives another than the Linux container's, which
    /// is owed from a cloud session.
    #[test]
    fn version_17_keeps_its_ground() {
        let v17 = TerrainConfig::for_version(17).expect("version 17 is carried");
        assert_eq!(v17, TerrainConfig::TENEBRIS_V17);
        assert_eq!(v17.rivers, Some(crate::rivers::RiverSettings::V17));
        assert_eq!(top_digest(&v17, 10_000), VERSION_17_TOP_DIGEST);
        assert_eq!(place_digest(&v17, 100_000), VERSION_17_PLACE_DIGEST);
        if cfg!(target_os = "macos") {
            assert_eq!(land_digest(&v17, 200_000), VERSION_17_LAND_DIGEST_MAC);
        }
    }

    const VERSION_17_TOP_DIGEST: u64 = 12_982_036_457_259_310_089;
    const VERSION_17_PLACE_DIGEST: u64 = 3_702_621_130_183_844_504;
    const VERSION_17_LAND_DIGEST_MAC: u64 = 17_409_769_858_525_143_472;

    /// Version 18 (`rivers-reach-the-sea` design 10) is version 17 with its
    /// rivers eased down to the sea: only `rivers` differs in the config; a
    /// new world is made on 18; its climate and its sites read version 17's
    /// ground; and off its rivers' and version 17's valleys every altitude,
    /// biome and top block is version 17's.
    #[test]
    fn version_18_is_version_17_off_its_rivers() {
        let v18 = TerrainConfig::for_version(18).expect("version 18 is carried");
        assert_eq!(v18, TerrainConfig::TENEBRIS_V18);
        assert_eq!(TerrainConfig::TENEBRIS, v18, "a new world is made on 18");
        assert_eq!(crate::terrain::GENERATOR_VERSION, 18);
        let v17 = TerrainConfig::TENEBRIS_V17;
        assert_eq!(
            TerrainConfig {
                rivers: v17.rivers,
                ..v18
            },
            v17
        );
        assert_eq!(v18.climate_ground(), v17.climate_ground());
        assert_eq!(v18.site_ground(), v17.site_ground());
        let (mut off, mut moved) = (0usize, 0usize);
        for d in sphere(100_000) {
            if crate::rivers::near(&v18, d, 60.0) || crate::rivers::near(&v17, d, 60.0) {
                moved += usize::from(surface_altitude(&v18, d) != surface_altitude(&v17, d));
                continue;
            }
            off += 1;
            let (h18, h17) = (surface_altitude(&v18, d), surface_altitude(&v17, d));
            assert_eq!(h18.to_bits(), h17.to_bits(), "{d}");
            assert_eq!(biome_at(&v18, d, h18), biome_at(&v17, d, h17), "{d}");
            assert_eq!(
                top_material(&v18, d, h18.floor()),
                top_material(&v17, d, h17.floor()),
                "{d}"
            );
        }
        assert!(off > 80_000, "{off} samples off the rivers");
        assert!(moved > 0, "version 18 moves some ground by its rivers");
        eprintln!("version 18: {moved} of 100,000 directions moved, all by a river");
    }

    /// A digest of the sea's places (`ocean::places::environment_at`) and the
    /// top cell over `n` directions, floored as the column floors them.
    fn place_digest(cfg: &TerrainConfig, n: usize) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for d in sphere(n) {
            let surface = surface_altitude(cfg, d).floor();
            let place =
                crate::ocean::places::environment_at(cfg, d, surface).map_or(0, |e| e as u64 + 1);
            let top = top_material(cfg, d, surface) as u64;
            for byte in (place | (top << 16)).to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        hash
    }

    /// Mountain cells over the shipped body, as (direction, floored surface).
    fn mountain_cells(cfg: &TerrainConfig, n: usize) -> Vec<(Vec3, f32)> {
        sphere(n)
            .filter_map(|d| {
                let f = surface_altitude(cfg, d).floor();
                (biome_at(cfg, d, f) == Biome::Mountains).then_some((d, f))
            })
            .collect()
    }

    /// Version 15 (`mountain-ground`) is version 14's ground with the
    /// mountain ground: every altitude and biome is version 14's, a top
    /// differs only on a Mountains cell, and only `mountains` and `trees`
    /// differ in the config. New worlds were made on 15 until 16 (B30).
    #[test]
    fn version_15_is_version_14_s_ground_with_the_mountain_ground() {
        let v15 = TerrainConfig::for_version(15).expect("version 15 is carried");
        assert_eq!(v15, TerrainConfig::TENEBRIS_V15);
        let v14 = TerrainConfig::TENEBRIS_V14;
        assert_eq!(
            TerrainConfig {
                mountains: None,
                trees: crate::flora::TreeTable::V10,
                ..v15
            },
            v14
        );
        // The climate and the city survey read the ground, not the trees:
        // version 15's are version 14's.
        let no_trees = |c: TerrainConfig| TerrainConfig {
            trees: crate::flora::TreeTable::V10,
            ..c
        };
        assert_eq!(no_trees(v15.climate_ground()), v14.climate_ground());
        assert_eq!(no_trees(v15.site_ground()), v14.site_ground());
        assert_eq!(digest(&v15, 10_000), digest(&v14, 10_000));
        for d in sphere(20_000) {
            let f = surface_altitude(&v15, d).floor();
            if biome_at(&v15, d, f) != Biome::Mountains {
                assert_eq!(top_material(&v15, d, f), top_material(&v14, d, f), "{d}");
            }
        }
    }

    /// Mountain flats are grassed or snowed in version 15, steep cells are
    /// stone, and crests over the snow line are scoured bare; version 14's
    /// mountains are stone and snow as they were.
    #[test]
    fn version_15_grasses_the_flats_and_scours_the_crests() {
        let v15 = TerrainConfig::TENEBRIS_V15;
        let m = v15.mountains.expect("version 15 has mountain ground");
        let (mut meadow, mut snowed, mut steep, mut crests) = (0, 0, 0, 0);
        for (d, f) in mountain_cells(&v15, 400_000) {
            let r = crate::mountain::relief(&v15, d, f);
            let top = top_material(&v15, d, f);
            let line = m.snow_line(&v15, d);
            if f > line && r.crest {
                assert_eq!(top, Material::Stone, "a crest at {d}");
                crests += 1;
            } else if r.flat && f <= line {
                assert!(
                    matches!(top, Material::Grass | Material::Dirt),
                    "{d}: {top:?}"
                );
                meadow += 1;
            } else if r.flat {
                assert_eq!(top, Material::Snow, "{d}");
                snowed += 1;
            } else if f <= line {
                assert_eq!(top, Material::Stone, "{d}");
                steep += 1;
            }
            let old = top_material(&TerrainConfig::TENEBRIS_V14, d, f);
            assert!(matches!(old, Material::Stone | Material::Snow));
            // The column tier's top is the same rule's (both tiers call
            // `top_material`), with soil under turf.
            if (meadow + snowed + steep) % 97 == 1 {
                let column = crate::column::generate_solid(&v15, d);
                let at = column.surface().expect("a mountain has ground");
                let got = column.material(at);
                // A vein can reach the top of a stone face (`ore`).
                assert!(
                    got == top || (top == Material::Stone && got == Material::Ore),
                    "{d}"
                );
                if top == Material::Grass {
                    assert_eq!(column.material(at - 1), Material::Soil, "{d}");
                }
            }
        }
        assert!(meadow > 0 && steep > 0, "{meadow} meadow, {steep} steep");
        assert!(
            snowed + crests > 0,
            "{snowed} snowed flats, {crests} crests"
        );
    }

    /// Version 12's beach back (`flora-v2` 12.13): dry, warm ground of the
    /// fields, the jungle or the desert just behind a beach, where the
    /// beach's acacias stand. A sweep finds some on version 12 and none on
    /// version 11; every one is over the high water (1.5 m), in the warm
    /// belt, and has a beach within 12 m on a denser check of 64 points.
    #[test]
    fn version_12_s_beach_back_is_dry_warm_ground_behind_a_beach() {
        let v12 = TerrainConfig::TENEBRIS_V12;
        let v11 = TerrainConfig::TENEBRIS_V11;
        let back = v12.beach_back.expect("version 12 has a beach back");
        let top = v12.sea_level_m + v12.beach_band_m;
        let (mut found, mut warm_low) = (0usize, 0usize);
        for d in sphere(400_000) {
            let h = surface_altitude(&v12, d).floor();
            let b = biome_at(&v12, d, h);
            assert!(!beach_back(&v11, d, h, b), "a version 11 back at {d}");
            if (top..top + back.rise_m).contains(&h)
                && d.y.abs() <= back.warm_latitude
                && matches!(b, Biome::Fields | Biome::Jungle | Biome::Desert)
            {
                warm_low += 1;
            }
            if !beach_back(&v12, d, h, b) {
                continue;
            }
            found += 1;
            assert!(
                h >= top && h > 1.5,
                "a back under the high water at {d}: {h}"
            );
            assert!(d.y.abs() <= back.warm_latitude, "a back in the cold at {d}");
            assert!(matches!(b, Biome::Fields | Biome::Jungle | Biome::Desert));
            let east = Vec3::Y.cross(d).normalize();
            let north = d.cross(east);
            let near = (1..=4).any(|ring| {
                (0..16).any(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 16.0;
                    let r = 3.0 * ring as f32;
                    let n =
                        (d + (east * a.cos() + north * a.sin()) * (r / v12.radius_m)).normalize();
                    ((v12.sea_level_m - 1.0)..top).contains(&surface_altitude(&v12, n))
                })
            });
            assert!(near, "no beach within 12 m of the back at {d}");
        }
        eprintln!("beach back: {found} of {warm_low} warm low samples of 400,000");
        assert!(found > 20, "only {found} beach back samples");
        assert!(found < warm_low, "every warm low cell is a back");
    }

    /// The city survey and the climate read version 12 without its swamps
    /// (`swamps` decisions 6 and 7), so its sites and its settled climate
    /// are version 11's.
    #[test]
    fn sites_and_climate_read_version_12_without_its_swamps() {
        let v12 = TerrainConfig::TENEBRIS_V12;
        let v11 = TerrainConfig::TENEBRIS_V11;
        assert_eq!(v12.site_ground(), v11.site_ground());
        assert_eq!(v12.climate_ground(), v11.climate_ground());
        assert_eq!(v12.climate_ground(), v11);
    }

    /// Version 11's ground, biomes and top blocks (`river-downhill`), pinned
    /// before version 12 (`swamps`) landed (CLAUDE.md, "Saved games survive
    /// every change"). Taken in the Linux container; the Mac's values are
    /// the owner's to take.
    #[test]
    fn version_11_keeps_its_ground() {
        let v11 = TerrainConfig::for_version(11).expect("version 11 is carried");
        assert_eq!(v11, TerrainConfig::TENEBRIS_V11);
        if cfg!(not(target_os = "macos")) {
            assert_eq!(digest(&v11, 10_000), VERSION_11_DIGEST);
            assert_eq!(top_digest(&v11, 10_000), VERSION_11_TOP_DIGEST);
            assert_eq!(land_digest(&v11, 200_000), VERSION_11_LAND_DIGEST);
        }
    }

    /// Prints version 11's digests, for pinning them. Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn print_version_11_digests() {
        let v11 = TerrainConfig::TENEBRIS_V11;
        println!(
            "V11 digest {} top {} land {}",
            digest(&v11, 10_000),
            top_digest(&v11, 10_000),
            land_digest(&v11, 200_000)
        );
    }

    const VERSION_11_DIGEST: u64 = 17_529_809_071_530_290_517;
    const VERSION_11_TOP_DIGEST: u64 = 3_220_481_899_684_298_056;
    const VERSION_11_LAND_DIGEST: u64 = 5_254_754_296_649_985_577;

    /// Version 10's ground, biomes and top blocks, pinned on constants of
    /// its own before version 11 (`swamps`) landed, so that nothing version
    /// 11 brings moves a version 10 world (CLAUDE.md, "Saved games survive
    /// every change"). Its trees are pinned by
    /// `flora::tests::every_version_keeps_where_its_trees_stand`.
    #[test]
    fn version_10_keeps_its_ground() {
        let v10 = TerrainConfig::for_version(10).expect("version 10 is carried");
        assert_eq!(v10, TerrainConfig::TENEBRIS_V10);
        assert_eq!(digest(&v10, 10_000), VERSION_10_DIGEST);
        assert_eq!(top_digest(&v10, 10_000), VERSION_10_TOP_DIGEST);
        // And on a denser sampling, which crosses version 10's swamp strip
        // about 2,000 times: every biome and top block (the floored
        // surface, which agrees across platforms, with what stands on it).
        // Taken in the Linux container; the Mac's maths library can move an
        // altitude's last bit, and a biome edge with it, so the Mac's value
        // is the owner's to take.
        if cfg!(not(target_os = "macos")) {
            assert_eq!(land_digest(&v10, 200_000), VERSION_10_LAND_DIGEST);
        }
    }

    /// The digest of the biome and the top block over the floored surface,
    /// on `n` directions: what a column shows, which the swamps change.
    fn land_digest(cfg: &TerrainConfig, n: usize) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for d in sphere(n) {
            let h = surface_altitude(cfg, d);
            let surface = h.floor();
            let word = (biome_at(cfg, d, h) as u64) << 40
                | (top_material(cfg, d, surface) as u64) << 32
                | u64::from((surface as i32) as u32);
            for byte in word.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        hash
    }

    /// Version 10's digests on 10,000 directions: its ground is version 9's,
    /// so they are version 9's values on each platform (the live comparison
    /// in `version_10_is_version_9_s_ground_with_m13_s_trees` holds that on
    /// every target), taken again here before version 11 landed.
    #[cfg(target_os = "macos")]
    const VERSION_10_DIGEST: u64 = 15_558_980_979_595_432_169;
    #[cfg(not(target_os = "macos"))]
    const VERSION_10_DIGEST: u64 = 4_200_192_246_974_754_388;
    const VERSION_10_TOP_DIGEST: u64 = 13_002_675_292_541_232_770;
    /// Version 10's biomes and top blocks on 200,000 directions, taken in
    /// the Linux container (x86_64) on 2026-11-18 before version 11 landed.
    const VERSION_10_LAND_DIGEST: u64 = 4_798_154_120_607_629_680;

    /// The ground digest differs by platform: the Mac's and the Linux
    /// container's, measured 2026-11-15 (`flora-v2` design 12.1). The split
    /// is the operating system's maths library, not the processor: an
    /// x86_64 build on the Mac gives the Mac's value (2026-11-16). The top
    /// blocks agree on both.
    #[cfg(target_os = "macos")]
    const VERSION_9_DIGEST: u64 = 15_558_980_979_595_432_169;
    #[cfg(not(target_os = "macos"))]
    const VERSION_9_DIGEST: u64 = 4_200_192_246_974_754_388;
    const VERSION_9_TOP_DIGEST: u64 = 13_002_675_292_541_232_770;

    /// The ground digest differs by platform: the Mac's and the Linux
    /// container's, measured 2026-11-15 (`flora-v2` design 12.1). The split
    /// is the operating system's maths library, not the processor: an
    /// x86_64 build on the Mac gives the Mac's value (2026-11-16). The top
    /// blocks agree on both.
    #[cfg(target_os = "macos")]
    const VERSION_8_DIGEST: u64 = 15_558_980_979_595_432_169;
    #[cfg(not(target_os = "macos"))]
    const VERSION_8_DIGEST: u64 = 4_200_192_246_974_754_388;
    const VERSION_8_TOP_DIGEST: u64 = 13_002_675_292_541_232_770;

    /// The ground digest differs by platform: the Mac's and the Linux
    /// container's, measured 2026-11-15 (`flora-v2` design 12.1). The split
    /// is the operating system's maths library, not the processor: an
    /// x86_64 build on the Mac gives the Mac's value (2026-11-16). The top
    /// blocks agree on both.
    #[cfg(target_os = "macos")]
    const VERSION_7_DIGEST: u64 = 9_167_527_543_725_899_224;
    #[cfg(not(target_os = "macos"))]
    const VERSION_7_DIGEST: u64 = 5_065_085_066_077_397_351;
    const VERSION_7_TOP_DIGEST: u64 = 10_634_382_923_396_087_003;

    /// A desert's rock follows the contours (survey G1): every desert cell at
    /// one height has the same top block, where the latitude bands gave one
    /// height both; and the rock is still about `desert_rock_frac` of it.
    #[test]
    fn a_deserts_rock_follows_the_contours() {
        let cfg = TerrainConfig::default();
        let mut by_height: std::collections::BTreeMap<i32, [usize; 2]> = Default::default();
        for d in sphere(60_000) {
            let surface = surface_altitude(&cfg, d).floor();
            if biome_at(&cfg, d, surface) != Biome::Desert {
                continue;
            }
            let rock = top_material(&cfg, d, surface) == Material::Rock;
            by_height.entry(surface as i32).or_default()[usize::from(rock)] += 1;
        }
        let mixed: Vec<_> = by_height
            .iter()
            .filter(|(_, [sand, rock])| *sand > 0 && *rock > 0)
            .collect();
        assert!(
            mixed.is_empty(),
            "heights with both sand and rock: {mixed:?}"
        );
        let (sand, rock) = by_height
            .values()
            .fold((0, 0), |(s, r), [a, b]| (s + a, r + b));
        let share = rock as f32 / (sand + rock) as f32;
        assert!(
            (0.07..=0.25).contains(&share),
            "rock is {:.1}% of the desert",
            share * 100.0
        );
        // Version 4's bands give one height both, which is what this tests.
        let v4 = TerrainConfig::TENEBRIS_V4;
        let mut v4_mixed = std::collections::BTreeMap::<i32, [bool; 2]>::new();
        for d in sphere(60_000) {
            let surface = surface_altitude(&v4, d).floor();
            if biome_at(&v4, d, surface) == Biome::Desert {
                let rock = top_material(&v4, d, surface) == Material::Rock;
                v4_mixed.entry(surface as i32).or_default()[usize::from(rock)] = true;
            }
        }
        assert!(v4_mixed.values().any(|[sand, rock]| *sand && *rock));
    }

    /// The primitive is the reference's `gnoise3d_seed` bit for bit: these
    /// values were computed by that function on these inputs.
    #[test]
    fn gradient_noise_is_the_references_bit_for_bit() {
        for (seed, p, want) in REFERENCE_NOISE {
            let got = gradient_noise(seed, p[0], p[1], p[2]);
            assert_eq!(
                got.to_bits(),
                want,
                "seed {seed:#x} at {p:?}: got {got} ({:#010x}) want {} ({want:#010x})",
                got.to_bits(),
                f32::from_bits(want)
            );
        }
    }

    /// The generator holds this body's budget: summits in the band the owner
    /// chose (survey H1, "about 290 m": 250 to 295 m, under the 300 m cloud
    /// base), the floor near 80 m, and roughly half the sphere is land, as
    /// the reference's seeded world is.
    #[test]
    fn relief_holds_the_budget_and_the_land_fraction() {
        let cfg = TerrainConfig::default();
        let n = 100_000;
        let (mut peak, mut floor, mut land) = (f32::MIN, f32::MAX, 0usize);
        for d in sphere(n) {
            let h = surface_altitude(&cfg, d);
            assert!(h.is_finite());
            peak = peak.max(h);
            floor = floor.min(h);
            if h >= cfg.sea_level_m {
                land += 1;
            }
        }
        let land = land as f32 / n as f32;
        let measured = format!(
            "summit {peak:.1} m, floor {floor:.1} m, land {:.1}%",
            land * 100.0
        );
        assert!((250.0..=295.0).contains(&peak), "{measured}");
        // The floor and the land band both moved with the land bias that broke
        // the supercontinent. The bias shifts the whole continent field down,
        // so the deepest basin goes with it (-125 m against -110 before), and
        // the land fraction is the POINT: above about 45% the sphere percolates
        // and the masses join up however finely the field is cut.
        assert!((-145.0..=-60.0).contains(&floor), "{measured}");
        assert!((0.30..=0.45).contains(&land), "{measured}");
    }

    /// The ground a walker crosses is as stepped as the reference's. Measured
    /// the same way on both generators: over land, the share of adjacent
    /// cells whose one-metre caps differ. The reference is 44.0% at a mean
    /// step of 0.56 m; before the land-scale split this was 14.2% at 0.17 m,
    /// because the finest feature in the whole height field was 188 m, which
    /// is sixty-six cells.
    #[test]
    fn the_ground_is_as_rough_as_the_reference() {
        let cfg = TerrainConfig::default();
        const TILE: f32 = 2.833;
        let step = TILE / cfg.radius_m;
        let (mut pairs, mut stepped, mut total) = (0usize, 0usize, 0.0f64);
        for d in sphere(20_000) {
            let h = surface_altitude(&cfg, d).floor();
            if h < cfg.sea_level_m {
                continue;
            }
            let (a, b) = d.any_orthonormal_pair();
            for axis in [a, b] {
                let n = (d + axis * step).normalize();
                let nh = surface_altitude(&cfg, n);
                if nh < cfg.sea_level_m {
                    continue;
                }
                pairs += 1;
                total += (nh.floor() - h).abs() as f64;
                if (nh.floor() - h).abs() >= 1.0 {
                    stepped += 1;
                }
            }
        }
        let share = stepped as f64 / pairs as f64;
        let mean = total / pairs as f64;
        assert!(
            share >= 0.33,
            "only {:.1}% of neighbours step, mean {mean:.2} m",
            share * 100.0
        );
        assert!(mean >= 0.4, "mean step {mean:.2} m");
        // And nothing in the field may be coarser than a few cells, which is
        // the cause the share above is only a symptom of.
        let finest = cfg.radius_m / (cfg.scale_of(cfg.detail_m) * 2.0);
        assert!(finest < 20.0, "finest feature {finest:.0} m");
        assert!(
            finest / TILE < 7.0,
            "finest feature {:.0} cells",
            finest / TILE
        );
    }

    /// A biome is a place a walker passes THROUGH, not a hemisphere they are
    /// stuck in: the moisture field is land-scale, so a kilometre of land
    /// crosses more than one of them.
    #[test]
    fn a_kilometre_of_land_crosses_more_than_one_biome() {
        let cfg = TerrainConfig::default();
        const TILE: f32 = 2.833;
        let step = TILE / cfg.radius_m;
        let mut walks = 0;
        let mut single = 0;
        for start in sphere(400) {
            if surface_altitude(&cfg, start) < cfg.sea_level_m + 4.0 {
                continue;
            }
            // Outside the cold band. What this test is about is whether the
            // MOISTURE field is fine enough that temperate land changes
            // character within a kilometre; the polar caps are a latitude band
            // and are uniform by construction, so a walk inside one staying
            // tundra is the generator being right, not a field being coarse.
            //
            // It has to say so explicitly because the two only came apart when
            // the land fraction dropped to break the supercontinent: the caps
            // are the same size in latitude but a much larger share of what
            // land is left (tundra went from 3.6% of the body to 9.5%), so
            // more walks start in them. Measured at the moment it first
            // failed, 14 of the 16 uniform walks were tundra and only 2 were
            // fields - the moisture variety had not moved at all.
            if start.y.abs() > cfg.cold_latitude {
                continue;
            }
            let (heading, _) = start.any_orthonormal_pair();
            let mut seen = std::collections::BTreeSet::new();
            let mut here = start;
            let mut dry = true;
            for _ in 0..(1_000.0 / TILE) as usize {
                here = (here + heading * step).normalize();
                let h = surface_altitude(&cfg, here);
                if h < cfg.sea_level_m {
                    dry = false;
                    break;
                }
                seen.insert(biome_at(&cfg, here, h));
            }
            if !dry {
                continue;
            }
            walks += 1;
            if seen.len() < 2 {
                single += 1;
            }
        }
        assert!(walks > 20, "only {walks} inland walks to judge");
        assert!(
            single * 4 < walks,
            "{single} of {walks} kilometre walks stayed inside one biome"
        );
    }

    /// How many times a kilometre's walk on temperate land crosses from one
    /// moisture third to another, on average over spread starts: the
    /// moisture field's grain as a walker meets it. Walks that leave the
    /// temperate land are not counted.
    fn edges_per_kilometre(cfg: &TerrainConfig) -> f32 {
        const TILE: f32 = 2.833;
        let step = TILE / cfg.radius_m;
        let temperate = |d: Vec3| {
            let h = surface_altitude(cfg, d);
            matches!(
                biome_at(cfg, d, h),
                Biome::Fields | Biome::Desert | Biome::Jungle | Biome::Swamp
            )
        };
        let third = |d: Vec3| {
            let m = moisture(cfg, d);
            usize::from(m >= cfg.desert_below) + usize::from(m > cfg.wet_above)
        };
        let (mut walks, mut edges) = (0usize, 0usize);
        for start in sphere(2_000) {
            if !temperate(start) {
                continue;
            }
            let (heading, _) = start.any_orthonormal_pair();
            let mut here = start;
            let mut last = third(here);
            let (mut crossed, mut stayed) = (0, true);
            for _ in 0..(1_000.0 / TILE) as usize {
                here = (here + heading * step).normalize();
                if !temperate(here) {
                    stayed = false;
                    break;
                }
                let now = third(here);
                crossed += usize::from(now != last);
                last = now;
            }
            if stayed {
                walks += 1;
                edges += crossed;
            }
        }
        assert!(walks > 20, "only {walks} temperate walks to judge");
        edges as f32 / walks as f32
    }

    /// The biomes are about four times the width they were (the owner:
    /// "about 4x bigger", survey B1): a kilometre of temperate land crosses
    /// at most a third as many biome edges as the same generator does with
    /// the old 188 m field, at the same thresholds, so only the width is
    /// compared. Measured when version 5 landed: 3.3 against 13.6
    /// (`bigger-biomes` decision 5a). Version 4 fails it, being the 188 m field.
    #[test]
    fn the_biomes_are_about_four_times_wider() {
        let now = TerrainConfig::default();
        let narrow_field = TerrainConfig {
            moisture_m: 188.0,
            ..now
        };
        let (wide, narrow) = (
            edges_per_kilometre(&now),
            edges_per_kilometre(&narrow_field),
        );
        assert!(
            wide * 3.0 <= narrow,
            "{wide:.1} biome edges a kilometre against the 188 m field's {narrow:.1}"
        );
    }

    /// The temperate land the moisture divides, as shares of fields, desert,
    /// and jungle with swamp, sampled at 60,000 directions.
    fn temperate_shares(cfg: &TerrainConfig) -> [f32; 3] {
        let mut count = [0usize; 3];
        for d in sphere(60_000) {
            let h = surface_altitude(cfg, d);
            match biome_at(cfg, d, h) {
                Biome::Fields => count[0] += 1,
                Biome::Desert => count[1] += 1,
                Biome::Jungle | Biome::Swamp => count[2] += 1,
                _ => {}
            }
        }
        let total = count.iter().sum::<usize>().max(1) as f32;
        count.map(|n| n as f32 / total)
    }

    /// Grass is not the majority: on the shipped seed and four others, no
    /// temperate biome holds half the temperate land. Version 6's desert is
    /// the sixth the owner chose, within a few points (survey B6: "10.5 %
    /// desert"), and the fields and the jungle with swamp each hold more than
    /// a third. Version 5 keeps its thirds, each at least a fifth (survey B2).
    #[test]
    fn grass_is_not_the_majority_on_five_seeds() {
        let mut failures = Vec::new();
        for seed in [TerrainConfig::TENEBRIS.seed, 1, 2, 0xB10E_5EED, 0x0dd_ba11] {
            let v6 = temperate_shares(&TerrainConfig {
                seed,
                ..TerrainConfig::TENEBRIS_V6
            });
            let v5 = temperate_shares(&TerrainConfig {
                seed,
                ..TerrainConfig::TENEBRIS_V5
            });
            let names = ["fields", "desert", "jungle and swamp"];
            for (i, share) in v6.iter().enumerate() {
                let band = if i == 1 { 0.12..=0.22 } else { 0.334..=0.5 };
                if !band.contains(share) {
                    failures.push(format!(
                        "v6 seed {seed:#x}: {} {:.1}%",
                        names[i],
                        share * 100.0
                    ));
                }
            }
            for (i, share) in v5.iter().enumerate() {
                if !(0.2..=0.5).contains(share) {
                    failures.push(format!(
                        "v5 seed {seed:#x}: {} {:.1}%",
                        names[i],
                        share * 100.0
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    /// Mountains stand on land: the ridges are multiplied by the continent,
    /// so nothing above the mountain elevation is within a beach of the sea.
    #[test]
    fn mountains_stand_on_land() {
        let cfg = TerrainConfig::default();
        let step = 2.833 / 4_800.0;
        for d in sphere(60_000) {
            if surface_altitude(&cfg, d) <= cfg.mountain_elev_m {
                continue;
            }
            let (a, b) = d.any_orthonormal_pair();
            for k in 0..8 {
                let angle = k as f32 * std::f32::consts::TAU / 8.0;
                let n = (d + (a * angle.cos() + b * angle.sin()) * step * 3.0).normalize();
                assert!(
                    surface_altitude(&cfg, n) >= cfg.sea_level_m,
                    "a mountain at {d:?} has sea three cells away"
                );
            }
        }
    }

    /// A river channel drains: walking downhill from a channel cell ends at
    /// or below the sea, within a bounded number of steps.
    #[test]
    fn rivers_reach_the_sea() {
        // The noise channels, versions 4 to 7; version 8's rivers have their
        // own test (`rivers::tests::every_river_cell_drains_to_the_sea`).
        let cfg = TerrainConfig::TENEBRIS_V7;
        let step = 2.833 / 4_800.0;
        let mut channels = 0;
        for d in sphere(40_000) {
            let h = surface_altitude(&cfg, d);
            if !(cfg.sea_level_m - cfg.river_depth_m + 0.5..cfg.sea_level_m).contains(&h) {
                continue;
            }
            if river_channel(&cfg, d) <= cfg.river_threshold {
                continue;
            }
            channels += 1;
            let (mut here, mut height) = (d, h);
            for _ in 0..4000 {
                if height < cfg.sea_level_m - cfg.river_depth_m + 0.25 {
                    break;
                }
                let (a, b) = here.any_orthonormal_pair();
                let mut best = (here, height);
                for k in 0..8 {
                    let angle = k as f32 * std::f32::consts::TAU / 8.0;
                    let next = (here + (a * angle.cos() + b * angle.sin()) * step).normalize();
                    let next_height = surface_altitude(&cfg, next);
                    if next_height < best.1 {
                        best = (next, next_height);
                    }
                }
                if best.0 == here {
                    break;
                }
                here = best.0;
                height = best.1;
            }
            assert!(
                height < cfg.sea_level_m,
                "a channel at {d:?} pooled at {height} m"
            );
        }
        assert!(
            channels > 20,
            "only {channels} channel samples on the sphere"
        );
    }

    /// Every biome and every top material occurs, and the classification is
    /// the same one the top block reads.
    #[test]
    fn every_biome_and_material_occurs_and_the_beach_is_sand() {
        let cfg = TerrainConfig::default();
        let mut biomes = std::collections::BTreeSet::new();
        let mut materials = std::collections::BTreeSet::new();
        for d in sphere(50_000) {
            let h = surface_altitude(&cfg, d);
            let b = biome_at(&cfg, d, h);
            biomes.insert(b);
            materials.insert(top_material(&cfg, d, h) as u16);
            if b == Biome::Beach {
                assert_eq!(top_material(&cfg, d, h), Material::Sand);
            }
        }
        for b in [
            Biome::Ocean,
            Biome::Beach,
            Biome::Fields,
            Biome::Desert,
            Biome::Jungle,
            Biome::Swamp,
            Biome::Mountains,
            Biome::Tundra,
        ] {
            assert!(biomes.contains(&b), "no {b:?} on the sphere");
        }
        assert!(materials.len() >= 6, "only {} materials", materials.len());
    }

    /// The measurement instrument behind the thresholds: what share of the
    /// sphere each biome and each top material takes, and the relief. Run
    /// with `--ignored --nocapture`; the reference's seeded world measured
    /// Ocean 45.4, Beach 15.7, Fields 27.8, Tundra 7.3, Desert 1.7, Jungle
    /// 1.0, Mountains 0.9, Swamp 0.1 percent.
    #[test]
    #[ignore]
    fn distribution_report() {
        let cfg = TerrainConfig::default();
        let n = 200_000;
        let mut biomes = std::collections::BTreeMap::new();
        let mut materials = std::collections::BTreeMap::new();
        let mut hist = [0usize; 16];
        for d in sphere(n) {
            let h = surface_altitude(&cfg, d);
            *biomes.entry(biome_at(&cfg, d, h)).or_insert(0usize) += 1;
            *materials
                .entry(top_material(&cfg, d, h) as u16)
                .or_insert(0usize) += 1;
            hist[(((h + 100.0) / 20.0).floor() as isize).clamp(0, 15) as usize] += 1;
        }
        let pct = |c: &usize| format!("{:.1}%", 100.0 * *c as f64 / n as f64);
        println!(
            "biomes: {:?}",
            biomes
                .iter()
                .map(|(k, v)| format!("{k:?} {}", pct(v)))
                .collect::<Vec<_>>()
        );
        println!(
            "materials: {:?}",
            materials
                .iter()
                .map(|(k, v)| format!("{k} {}", pct(v)))
                .collect::<Vec<_>>()
        );
        println!(
            "height, 20 m bins from -100: {:?}",
            hist.iter().map(pct).collect::<Vec<_>>()
        );
    }

    /// The measurement instrument behind `swamps` (design, "Measured"): for a
    /// generator version (`PBD_SWAMP_VERSIONS`, default "10"), each biome's
    /// share of the land, where the swamps are (latitude, height, by a river
    /// or the sea), and how much land is low, wet, flat and by water, which
    /// is the land a swamp rule could take. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn swamp_report() {
        const TILE: f32 = 2.833;
        let versions: Vec<u32> = std::env::var("PBD_SWAMP_VERSIONS")
            .unwrap_or_else(|_| "10".into())
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        for version in versions {
            let cfg = TerrainConfig::for_version(version).unwrap();
            let n = 200_000;
            let mut land = 0usize;
            let mut biomes = std::collections::BTreeMap::<Biome, usize>::new();
            let mut swamp_lat = [0usize; 10];
            let mut swamp_h = [0usize; 8];
            let (mut swamp_river, mut swamp_coast) = (0usize, 0usize);
            let mut swamp_rimmed = 0usize;
            let mut swamp_wet = 0usize;
            let mut swamp_was = std::collections::BTreeMap::<Biome, usize>::new();
            let mut patches = Vec::new();
            let mut swamp_tops = std::collections::BTreeMap::<u16, usize>::new();
            // Jungle by height, the moisture over temperate land.
            let mut jungle_h = [0usize; 8];
            let mut moist = Vec::new();
            // Low (2..=H m), flat (no neighbour over 1 m off), by water
            // (river within 60 m or sea within 120 m), by moisture third.
            let heights = [5.0f32, 8.0, 10.0, 12.0, 15.0, 20.0];
            let mut low = [[0usize; 3]; 6];
            let mut low_flat = [[0usize; 3]; 6];
            let mut low_flat_water = [[0usize; 3]; 6];
            let step = TILE / cfg.radius_m;
            let ring = |d: Vec3, metres: f32| {
                let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
                let north = d.cross(east);
                (0..6).map(move |k| {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    (d + (east * a.cos() + north * a.sin()) * (metres / cfg.radius_m)).normalize()
                })
            };
            let hbin = |h: f32| match h {
                h if h < 5.0 => 0,
                h if h < 8.0 => 1,
                h if h < 10.0 => 2,
                h if h < 12.0 => 3,
                h if h < 15.0 => 4,
                h if h < 20.0 => 5,
                h if h < 30.0 => 6,
                _ => 7,
            };
            let _ = step;
            for d in sphere(n) {
                let h = surface_altitude(&cfg, d);
                let b = biome_at(&cfg, d, h);
                if b == Biome::Ocean {
                    continue;
                }
                land += 1;
                *biomes.entry(b).or_default() += 1;
                let temperate = matches!(
                    b,
                    Biome::Fields | Biome::Desert | Biome::Jungle | Biome::Swamp
                );
                let m = moisture(&cfg, d);
                if temperate {
                    moist.push(m);
                }
                if b == Biome::Jungle {
                    jungle_h[hbin(h)] += 1;
                }
                let third = usize::from(m >= cfg.desert_below) + usize::from(m > cfg.wet_above);
                let by_river = crate::rivers::near(&cfg, d, 60.0) || in_river(&cfg, d);
                let by_sea = || {
                    [40.0, 80.0, 120.0]
                        .iter()
                        .any(|&r| ring(d, r).any(|p| surface_altitude(&cfg, p) < cfg.sea_level_m))
                };
                if b == Biome::Swamp {
                    let lat = crate::geo::lat_lon(d).lat.to_degrees().abs();
                    swamp_lat[((lat / 10.0) as usize).min(9)] += 1;
                    swamp_h[hbin(h)] += 1;
                    swamp_river += usize::from(by_river);
                    swamp_coast += usize::from(by_sea());
                    *swamp_tops
                        .entry(top_material(&cfg, d, h.floor()) as u16)
                        .or_default() += 1;
                    swamp_rimmed += usize::from(crate::rivers::rimmed(&cfg, d, h.floor()));
                    swamp_wet += usize::from(m > cfg.wet_above);
                    let without = TerrainConfig {
                        swamps: None,
                        ..cfg
                    };
                    *swamp_was.entry(biome_at(&without, d, h)).or_default() += 1;
                    if let Some(s) = cfg.swamps.as_ref() {
                        patches.push(swamp_patch(&cfg, s, d));
                    }
                }
                if temperate && h >= cfg.sea_level_m + cfg.beach_band_m && h < 20.0 {
                    let flat = ring(d, TILE)
                        .all(|p| (surface_altitude(&cfg, p).floor() - h.floor()).abs() <= 1.0);
                    let water = flat && (by_river || by_sea());
                    for (i, &top) in heights.iter().enumerate() {
                        if h < top {
                            low[i][third] += 1;
                            low_flat[i][third] += usize::from(flat);
                            low_flat_water[i][third] += usize::from(water);
                        }
                    }
                }
            }
            let pct = |c: usize| 100.0 * c as f64 / land as f64;
            println!("== version {version}: land {land} of {n} samples");
            println!(
                "  biomes (% of land): {}",
                biomes
                    .iter()
                    .map(|(k, v)| format!("{k:?} {:.2}", pct(*v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let swamp = biomes.get(&Biome::Swamp).copied().unwrap_or(0);
            let sw = |c: usize| 100.0 * c as f64 / swamp.max(1) as f64;
            println!(
                "  swamp {swamp} samples; by latitude (10-degree bands from the equator, % of swamp): {:?}",
                swamp_lat
                    .iter()
                    .map(|&c| format!("{:.0}", sw(c)))
                    .collect::<Vec<_>>()
            );
            println!(
                "  swamp by height (<5,<8,<10,<12,<15,<20,<30,more; % of swamp): {:?}",
                swamp_h
                    .iter()
                    .map(|&c| format!("{:.0}", sw(c)))
                    .collect::<Vec<_>>()
            );
            println!(
                "  swamp within 60 m of a river {:.0}%, within 120 m of the sea {:.0}%; tops {:?}",
                sw(swamp_river),
                sw(swamp_coast),
                swamp_tops
                    .iter()
                    .map(|(k, v)| format!("{k}:{:.0}%", sw(*v)))
                    .collect::<Vec<_>>()
            );
            patches.sort_by(f32::total_cmp);
            let patch_at = |p: f32| {
                patches
                    .get(((patches.len().max(1) - 1) as f32 * p) as usize)
                    .copied()
                    .unwrap_or(0.0)
            };
            println!(
                "  swamp in the wet third (jungle moisture) {:.0}%; without the swamp rule it would be {}",
                sw(swamp_wet),
                swamp_was
                    .iter()
                    .map(|(k, v)| format!("{k:?} {:.0}%", sw(*v)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            println!(
                "  swamp rimmed (a pool would hold) {:.0}%; patch field p25 {:.3} p50 {:.3} p75 {:.3} p90 {:.3}",
                sw(swamp_rimmed),
                patch_at(0.25),
                patch_at(0.5),
                patch_at(0.75),
                patch_at(0.9)
            );
            let jungle = biomes.get(&Biome::Jungle).copied().unwrap_or(0).max(1);
            println!(
                "  jungle by height (<5,<8,<10,<12,<15,<20,<30,more; % of jungle): {:?}",
                jungle_h
                    .iter()
                    .map(|&c| format!("{:.1}", 100.0 * c as f64 / jungle as f64))
                    .collect::<Vec<_>>()
            );
            moist.sort_by(f32::total_cmp);
            let at = |p: f32| moist[((moist.len() - 1) as f32 * p) as usize];
            println!(
                "  moisture over temperate land: p10 {:.3} p25 {:.3} p50 {:.3} p75 {:.3} p90 {:.3}; desert below {:.3}, wet above {:.3}",
                at(0.1),
                at(0.25),
                at(0.5),
                at(0.75),
                at(0.9),
                cfg.desert_below,
                cfg.wet_above
            );
            for (i, top) in heights.iter().enumerate() {
                let f = |a: [usize; 3]| {
                    format!(
                        "dry {:.2} mid {:.2} wet {:.2}",
                        pct(a[0]),
                        pct(a[1]),
                        pct(a[2])
                    )
                };
                println!(
                    "  temperate land 2..{top} m (% of land): all [{}]; flat [{}]; flat by water [{}]",
                    f(low[i]),
                    f(low_flat[i]),
                    f(low_flat_water[i])
                );
            }
        }
    }

    /// A capture locator for `swamps` (task 4.1): the version 12 swamps
    /// nearest the default spawn with pools in them, as `--at` latitude and
    /// longitude, the coast's and the rivers' apart. Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn swamp_places_near_the_spawn() {
        let cfg = TerrainConfig::TENEBRIS_V12;
        let spawn = Vec3::new(0.8776, 0.4794, 0.0).normalize();
        let mut found = Vec::new();
        for d in sphere(400_000) {
            let h = surface_altitude(&cfg, d);
            if biome_at(&cfg, d, h) != Biome::Swamp {
                continue;
            }
            let east = Vec3::Y.cross(d).normalize_or(Vec3::X);
            let north = d.cross(east);
            let (mut swamp, mut pools) = (0, 0);
            for ring in [8.0f32, 16.0, 24.0] {
                for k in 0..12 {
                    let a = k as f32 * std::f32::consts::TAU / 12.0;
                    let n = (d + (east * a.cos() + north * a.sin()) * (ring / cfg.radius_m))
                        .normalize();
                    let nh = surface_altitude(&cfg, n);
                    if biome_at(&cfg, n, nh) == Biome::Swamp {
                        swamp += 1;
                        pools += usize::from(top_material(&cfg, n, nh.floor()) == Material::Water);
                    }
                }
            }
            if swamp >= 34 && pools >= 4 {
                let ll = crate::geo::lat_lon(d);
                found.push((
                    d.angle_between(spawn) * cfg.radius_m,
                    ll.lat.to_degrees(),
                    ll.lon.to_degrees(),
                    h,
                    pools,
                ));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (m, lat, lon, h, pools) in found.iter().take(12) {
            println!(
                "{m:.0} m from the spawn: --at {lat:.4} {lon:.4}, {h:.1} m, {pools} pools of 36 round it"
            );
        }
    }

    /// Every land altitude of `cfg` on `n` directions, sorted.
    fn land_heights(cfg: &TerrainConfig, n: usize) -> Vec<f32> {
        let mut land: Vec<f32> = sphere(n)
            .map(|d| surface_altitude(cfg, d))
            .filter(|&h| h >= cfg.sea_level_m)
            .collect();
        land.sort_by(f32::total_cmp);
        land
    }

    /// Version 6 raises the ranges and not the lowland (`taller-mountains`
    /// decision 1): its median land stands within 5 m of version 5's (47.3 m
    /// against 43.9 m measured), where scaling the ridges or the land would
    /// have lifted it 16 to 40 m.
    #[test]
    fn version_6_keeps_the_lowland() {
        let median = |version| {
            let land = land_heights(&TerrainConfig::for_version(version).unwrap(), 100_000);
            land[land.len() / 2]
        };
        let (v5, v6) = (median(5), median(6));
        assert!(
            (v6 - v5).abs() < 5.0,
            "median land {v5:.1} m on version 5 and {v6:.1} m on version 6"
        );
    }

    /// A mountainside is a slope, not a cliff (survey H3, walkable): over
    /// land above 120 m, no more than 1% of the steps to the next cell are
    /// 3 m or more, which the walker cannot climb in one jump. The ranges
    /// are wide enough that a taller summit is no steeper.
    #[test]
    fn version_6s_mountainsides_can_be_walked() {
        const TILE: f32 = 2.833;
        let cfg = TerrainConfig::for_version(6).unwrap();
        let step = TILE / cfg.radius_m;
        let (mut pairs, mut walls) = (0usize, 0usize);
        for d in sphere(200_000) {
            let h = surface_altitude(&cfg, d);
            if h <= 120.0 {
                continue;
            }
            let (a, b) = d.any_orthonormal_pair();
            for axis in [a, b] {
                let next = surface_altitude(&cfg, (d + axis * step).normalize());
                pairs += 1;
                if (next.floor() - h.floor()).abs() >= 3.0 {
                    walls += 1;
                }
            }
        }
        assert!(pairs > 1_000, "only {pairs} steps over 120 m");
        let share = walls as f32 / pairs as f32;
        assert!(
            share <= 0.01,
            "{:.2}% of {pairs} steps over 120 m are 3 m or more",
            share * 100.0
        );
    }

    /// The measurement instrument behind version 6's lines (`taller-mountains`
    /// decision 3): for versions 5 and 6, the land's height percentiles and
    /// summit, the share of the land above each candidate Mountains
    /// threshold, the Mountains biome's share at the version's own, and how
    /// much of it steps 3 m or more to the next cell. Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn relief_report() {
        const TILE: f32 = 2.833;
        for version in [5, 6] {
            let cfg = TerrainConfig::for_version(version).unwrap();
            let step = TILE / cfg.radius_m;
            let mut land = Vec::new();
            let (mut mountains, mut walls) = (0usize, 0usize);
            let (mut snowcap, mut temperate) = (0usize, 0usize);
            for d in sphere(300_000) {
                let h = surface_altitude(&cfg, d);
                if h < cfg.sea_level_m {
                    continue;
                }
                land.push(h);
                if d.y.abs() <= cfg.cold_latitude {
                    temperate += 1;
                }
                if biome_at(&cfg, d, h) == Biome::Mountains {
                    mountains += 1;
                    let (a, _) = d.any_orthonormal_pair();
                    let next = surface_altitude(&cfg, (d + a * step).normalize());
                    if (next.floor() - h.floor()).abs() >= 3.0 {
                        walls += 1;
                    }
                    if top_material(&cfg, d, h.floor()) == Material::Snow {
                        snowcap += 1;
                    }
                }
            }
            land.sort_by(f32::total_cmp);
            let at = |p: f32| land[((land.len() - 1) as f32 * p) as usize];
            let share = |c: usize| 100.0 * c as f32 / land.len() as f32;
            println!(
                "version {version}: median {:.1} m, p90 {:.1}, p99 {:.1}, p99.9 {:.1}, summit {:.1} m; \
                 Mountains (over {} m) {:.1}% of land, {:.1}% of it stepping 3 m or more, \
                 {:.1}% of it snow-capped; temperate land {:.1}%",
                at(0.5),
                at(0.9),
                at(0.99),
                at(0.999),
                at(1.0),
                cfg.mountain_elev_m,
                share(mountains),
                100.0 * walls as f32 / mountains.max(1) as f32,
                100.0 * snowcap as f32 / mountains.max(1) as f32,
                share(temperate),
            );
            let over: Vec<String> = (0..=16)
                .map(|i| 100.0 + 10.0 * i as f32)
                .map(|m| {
                    let c = land.iter().filter(|&&h| h > m).count();
                    format!("{m:.0} m {:.1}%", share(c))
                })
                .collect();
            println!("  land over: {}", over.join(", "));
        }
    }

    /// How BUMPY the ground is, which is the thing a walker feels and a
    /// picture shows: over land, the share of adjacent cells whose one-metre
    /// quantised caps differ at all, and by how much. A surface that reads as
    /// smooth is one where most neighbours share a height. Also the finest
    /// wavelength each term carries, in metres, since a height field has
    /// nothing to show below the shortest one in it. Run with `--ignored
    /// --nocapture`; the same numbers off `tenebris-core` are the reference.
    #[test]
    #[ignore]
    fn roughness_report() {
        let cfg = TerrainConfig::default();
        let radius = cfg.radius_m;
        const TILE: f32 = 2.833;
        let step = TILE / radius;
        let (mut pairs, mut stepped, mut total) = (0usize, 0usize, 0.0f64);
        for d in sphere(40_000) {
            let h = surface_altitude(&cfg, d).floor();
            if h < cfg.sea_level_m {
                continue;
            }
            let (a, b) = d.any_orthonormal_pair();
            for axis in [a, b] {
                let n = (d + axis * step).normalize();
                if surface_altitude(&cfg, n) < cfg.sea_level_m {
                    continue;
                }
                let delta = (surface_altitude(&cfg, n).floor() - h).abs();
                pairs += 1;
                total += delta as f64;
                if delta >= 1.0 {
                    stepped += 1;
                }
            }
        }
        println!(
            "neighbours {pairs}: {:.1}% differ by a block or more, mean step {:.2} m",
            100.0 * stepped as f64 / pairs as f64,
            total / pairs as f64
        );
        for (name, scale, octaves, lacunarity) in [
            ("continent", cfg.continent_scale, 6u32, 2.0f32),
            ("mountain", cfg.scale_of(cfg.mountain_m), 4, 2.2),
            ("hill", cfg.scale_of(cfg.hill_m), 3, 2.0),
            ("detail", cfg.scale_of(cfg.detail_m), 2, 2.0),
            ("river", cfg.scale_of(cfg.river_m), 4, 2.0),
            ("moisture", cfg.scale_of(cfg.moisture_m), 4, 2.0),
        ] {
            let finest = radius / (scale * lacunarity.powi(octaves as i32 - 1));
            println!(
                "  {name:9} coarsest {:7.0} m, finest {finest:6.0} m = {:5.0} cells",
                radius / scale,
                finest / TILE
            );
        }
    }

    /// Computed by `tenebris_core::rng::gnoise3d_seed` on these inputs.
    const REFERENCE_NOISE: [(u64, [f32; 3], u32); 4] = [
        (0x5eed_2026, [0.3, 0.7, 0.2], 0xbebfa87c),
        (0x561cb73764fea0f2, [1.9, -2.3, 0.4], 0x3eacb970),
        (1, [12.5, 3.25, -7.75], 0xbc87d600),
        (0xB10E_5EED, [0.0, 0.0, 0.0], 0x00000000),
    ];
}
