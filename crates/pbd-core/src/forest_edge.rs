//! A forest's rim thins into the open (`intro-cutscene` design 58; owner,
//! 2026-12-04: "can we blend the tree line better for planets?").
//!
//! A world's tree density is a number per biome ([`crate::flora::TreeTable`])
//! and its biomes are thresholds of smooth fields (the height over the
//! beach, the moisture, a coastal swamp's height for its wetness), so
//! without this a forest steps from full to none across one cell. Here a
//! cell near such a threshold stands a density eased between the two
//! sides', by where it lies across a band of that same field, with a
//! wander noise so the line is not a contour. The cell also learns the
//! biome on the band's other side, whose ground colour it takes a little
//! of.
//!
//! Decided once per record on the CPU and written into the record's word
//! ([`crate::flora::EDGE_LEVELS`]), so every tier that rolls a tree reads
//! the same answer. Derived from the generator, never saved.

use crate::ecumenopolis::city_noise;
use crate::planet_gen::{Biome, TerrainConfig, biome_at, moisture};
use glam::Vec3;

/// A world's forest edges: the three bands' widths and their wander.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForestEdge {
    /// The coast band, metres of height over the beach's top (sea level
    /// plus `beach_band_m`): from the first, out on the beach, where the
    /// density is the beach's, to the second, inland, where it is the
    /// inland's.
    pub coast_m: (f32, f32),
    /// How far the wander moves the coast band, +- metres.
    pub coast_wander_m: f32,
    /// The wet band's half-width in moisture about `wet_above`, between
    /// the fields' density and the jungle's, and its wander, +-.
    pub wet_band: f32,
    pub wet_wander: f32,
    /// A coastal swamp's band, +- metres of its own coordinate (its height
    /// over the sea less `coast_m` times its wetness), and its wander.
    pub swamp_m: f32,
    pub swamp_wander_m: f32,
    /// The wander noise's two scales, metres, and their weights.
    pub wander_scales_m: (f32, f32),
    pub wander_weights: (f32, f32),
    /// How many cells a crown covers, about: the band eases the canopy's
    /// cover (`1 - exp(-density / 256 * crown_cells)`), not the density,
    /// so the forest opens across the band rather than staying closed
    /// until its last cell (a closed canopy needs few trees under big
    /// crowns).
    pub crown_cells: f32,
}

impl ForestEdge {
    /// Sequoia v4's (design 58): giant crowns 9 m across over 2.12 m
    /// cells, about 16 cells, a spire's and a glowcap's fewer.
    pub const SEQUOIA: Self = Self {
        coast_m: (-3.0, 7.0),
        coast_wander_m: 2.5,
        wet_band: 0.010,
        wet_wander: 0.006,
        swamp_m: 4.0,
        swamp_wander_m: 2.5,
        wander_scales_m: (60.0, 18.0),
        wander_weights: (0.65, 0.35),
        crown_cells: 10.0,
    };
    /// Solaria v5's: garden crowns 4 to 6 m across over 2.83 m cells.
    pub const SOLARIA: Self = Self {
        crown_cells: 3.0,
        ..Self::SEQUOIA
    };

    /// A density's canopy cover, 0..1.
    pub fn cover(&self, density: f32) -> f32 {
        1.0 - (-density.max(0.0) / 256.0 * self.crown_cells).exp()
    }

    /// The density from `a` to `b` at `t`, eased in cover.
    pub fn ease(&self, a: f32, b: f32, t: f32) -> f32 {
        let c = lerp(self.cover(a), self.cover(b), t).min(0.9999);
        -(1.0 - c).ln() * 256.0 / self.crown_cells
    }
}

/// The wander noise's salts.
pub const SALTS: [u32; 2] = [0x5e1, 0x5e2];

/// What a cell in a band stands: its trees per 256, and the biome on the
/// band's other side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub density: f32,
    pub other: Biome,
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The wander at a place, -1..1: two octaves of value noise. `p` is
/// planet-frame metres on the world's sphere.
pub fn wander(e: &ForestEdge, p: Vec3) -> f32 {
    let a = city_noise(p / e.wander_scales_m.0, SALTS[0]) * 2.0 - 1.0;
    let b = city_noise(p / e.wander_scales_m.1, SALTS[1]) * 2.0 - 1.0;
    e.wander_weights.0 * a + e.wander_weights.1 * b
}

/// The band a cell lies in, or `None` where it stands its own biome's
/// density (no band, a world without them, or a biome no band reaches:
/// the sea, desert, mountains and tundra). `direction` is the cell's unit
/// direction, `surface_m` its floored surface height (the record's), and
/// `biome` its biome there.
pub fn band(cfg: &TerrainConfig, direction: Vec3, surface_m: f32, biome: Biome) -> Option<Band> {
    let e = cfg.forest_edge.as_ref()?;
    if !matches!(
        biome,
        Biome::Beach | Biome::Fields | Biome::Jungle | Biome::Swamp
    ) {
        return None;
    }
    let sea = cfg.sea_level_m;
    if surface_m < sea {
        return None;
    }
    let dens = |b: Biome| cfg.trees.density[b as usize] as f32;
    let top = sea + cfg.beach_band_m;
    let p = direction * cfg.radius_m;
    let w = wander(e, p);
    let m = moisture(cfg, direction);
    // The land the place is, or would be just over the beach.
    let (land_b, land_m) = if biome == Biome::Beach {
        (biome_at(cfg, direction, top), top)
    } else {
        (biome, surface_m)
    };
    let mut land = dens(land_b);
    let mut land_other = land_b;
    // The wet band: the fields' density into the jungle's.
    if matches!(land_b, Biome::Fields | Biome::Jungle) {
        let t = smoothstep(
            -1.0,
            1.0,
            (m - cfg.wet_above + e.wet_wander * w) / e.wet_band,
        );
        if t > 0.0 && t < 1.0 {
            land = e.ease(dens(Biome::Fields), dens(Biome::Jungle), t);
            land_other = if land_b == Biome::Fields {
                Biome::Jungle
            } else {
                Biome::Fields
            };
        }
    }
    // The coastal swamp's band: the swamp's density into the land beside.
    if let Some(sw) = cfg.swamps.as_ref()
        && matches!(land_b, Biome::Fields | Biome::Jungle | Biome::Swamp)
    {
        let wet = smoothstep(sw.wet_from, sw.wet_full, m);
        let over = land_m - sea;
        let coastal = over < sw.coast_m * wet;
        // A swamp by a river, or by the old low-and-wet rule, keeps its own.
        let beside = if land_b == Biome::Swamp {
            if !coastal || (m > cfg.wet_above && land_m < cfg.swamp_max_elev_m) {
                None
            } else if m > cfg.wet_above {
                Some((Biome::Jungle, dens(Biome::Jungle)))
            } else {
                Some((Biome::Fields, dens(Biome::Fields)))
            }
        } else {
            Some((land_b, land))
        };
        if let Some((land_side, land_side_d)) = beside {
            let x = (over - sw.coast_m * wet + e.swamp_wander_m * w) / e.swamp_m;
            let t = smoothstep(-1.0, 1.0, x);
            if t > 0.0 && t < 1.0 {
                land = e.ease(dens(Biome::Swamp), land_side_d, t);
                land_other = if land_b == Biome::Swamp {
                    land_side
                } else {
                    Biome::Swamp
                };
            }
        }
    }
    // The coast band: the beach's density into the land's.
    let x = surface_m - top + e.coast_wander_m * w;
    let t = smoothstep(e.coast_m.0, e.coast_m.1, x);
    let density = e.ease(dens(Biome::Beach), land, t);
    let other = if biome == Biome::Beach {
        land_b
    } else if t < 1.0 {
        Biome::Beach
    } else {
        land_other
    };
    if (density - dens(biome)).abs() < 0.5 || other == biome {
        return None;
    }
    Some(Band { density, other })
}

/// The band's bits of a record's word (`flora::TREE_LINE_SHIFT` and
/// `flora::EDGE_OTHER_SHIFT`), nought where there is no band.
pub fn word_bits(cfg: &TerrainConfig, direction: Vec3, surface_m: f32, biome: Biome) -> u32 {
    band(cfg, direction, surface_m, biome).map_or(0, |b| {
        crate::flora::edge_level(b.density) << crate::flora::TREE_LINE_SHIFT
            | (b.other as u32) << crate::flora::EDGE_OTHER_SHIFT
    })
}

/// How much of the other side's ground colour a cell in a band takes: by
/// how far its density has come toward the other side's, twice that, at
/// most [`GROUND`] (the shader's `edge_ground`, held to this by a test).
pub fn ground_weight(own_density: f32, other_density: f32, density: f32) -> f32 {
    if (other_density - own_density).abs() < 0.5 {
        return 0.0;
    }
    let f = ((density - own_density) / (other_density - own_density)).clamp(0.0, 1.0);
    GROUND * (2.0 * f).min(1.0)
}

/// The most of the other side's ground colour a cell takes, at the line.
pub const GROUND: f32 = 0.5;

#[cfg(test)]
mod tests;
