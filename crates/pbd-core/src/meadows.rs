//! A garden world's greens from its own ground (`intro-cutscene` design 54;
//! owner, 2026-12-04: "the green is also kinda too uniform"). Solaria draws
//! its fields, jungles and swamps from one sheet, so without this every
//! green top, tuft and crown is the same lime.
//!
//! A meadow's wetness is its biome (fields dry, swamp wetter, jungle
//! wettest), its height (low ground by the water wetter, ridges drier) and a
//! broad value noise. Its shade is a multiplier on the green, in linear
//! light, between three stops in the world's own palette: dry yellow-green,
//! the meadow as drawn, and the woods' deeper green; a fine noise moves the
//! value so neighbouring patches differ. In a dry-to-meadow field a whole
//! cell may draw the sheet's flowered meadow, where a patch noise is high.
//! Each plant takes its own value and hue from its seed.
//!
//! Derived from the place, never saved. Drawn by `planet_surface.wgsl`,
//! which ports these functions line for line (a test holds its constants to
//! these), and by the far sphere's bake, so every tier shows the same green
//! at the same place (`lods-share-one-look`).

use crate::ecumenopolis::city_noise;
use crate::planet_gen::Biome;
use glam::Vec3;

/// A world's meadows: how much of the shade it takes (0 none, 1 all).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meadows {
    pub strength: f32,
}

impl Meadows {
    /// Solaria v4's (design 54).
    pub const SOLARIA: Self = Self { strength: 1.0 };
}

/// The broad and fine wetness noises' scales, metres.
pub const BROAD_M: f32 = 300.0;
pub const FINE_M: f32 = 90.0;
/// The patch-to-patch value noise's scale, metres, and its reach (+-).
pub const JITTER_M: f32 = 30.0;
pub const JITTER: f32 = 0.12;
/// The wildflower patches' noise scale, metres, the noise band they fill
/// in, and the most of a patch's cells that flower.
pub const FLOWER_M: f32 = 90.0;
pub const FLOWER_BAND: (f32, f32) = (0.55, 0.75);
pub const FLOWER_MOST: f32 = 0.85;
/// Flowers thin out as the meadow grows wetter over this band, and none
/// grow past its end, so a patch fades rather than stops.
pub const FLOWER_WET: (f32, f32) = (0.50, 0.62);
/// The noises' salts: broad, fine, jitter, flowers, and a cell's roll.
pub const SALTS: [u32; 5] = [0x3e1, 0x3e2, 0x3e3, 0x3e4, 0x3e5];
/// How much wetter each green biome is: fields, jungle, swamp.
pub const WET_FIELDS: f32 = 0.12;
pub const WET_JUNGLE: f32 = 0.45;
pub const WET_SWAMP: f32 = 0.3;
/// Height dries a meadow: by `DRY_K` at `DRY_M` metres over the radius and
/// above; and the low ground under `LOW_M` is up to `LOW_K` wetter.
pub const DRY_M: f32 = 70.0;
pub const DRY_K: f32 = 0.30;
pub const LOW_M: f32 = 8.0;
pub const LOW_K: f32 = 0.12;
/// The three stops, linear multipliers on the green: dry yellow-green, the
/// meadow as drawn, and the woods. On Solaria's lime ground (sRGB 113, 172,
/// 37) dry is about (159, 165, 44) and the woods (75, 139, 38).
pub const DRY: [f32; 3] = [2.10, 0.92, 1.40];
pub const MEADOW: [f32; 3] = [1.0, 1.0, 1.0];
pub const WOODS: [f32; 3] = [0.42, 0.62, 1.10];
/// Where the stops sit on the wetness: dry eases into the meadow over the
/// first pair, the meadow into the woods over the second.
pub const DRY_EASE: (f32, f32) = (0.15, 0.50);
pub const WOODS_EASE: (f32, f32) = (0.50, 0.85);
/// How much of the place's shade a tree's crown takes: a crown on a dry
/// ridge yellows less than the grass under it.
pub const CROWN: f32 = 0.6;
/// Each plant's own value (+-) and hue nudge (+-), `tree_tint`'s terms.
pub const PLANT_VALUE: f32 = 0.18;
pub const PLANT_HUE: f32 = 0.14;

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

/// How much wetter a biome's meadow is, or `None` for one that is not
/// green (its colour is left alone).
pub fn biome_wet(biome: Biome) -> Option<f32> {
    match biome {
        Biome::Fields => Some(WET_FIELDS),
        Biome::Jungle => Some(WET_JUNGLE),
        Biome::Swamp => Some(WET_SWAMP),
        _ => None,
    }
}

/// A meadow's wetness, 0 dry to 1 wet. `p` is planet-frame metres on the
/// world's sphere (a direction times its radius), `height_m` metres over the
/// radius.
pub fn wetness(p: Vec3, height_m: f32, biome: Biome) -> Option<f32> {
    let b = biome_wet(biome)?;
    let n = 0.55 * city_noise(p / BROAD_M, SALTS[0]) + 0.45 * city_noise(p / FINE_M, SALTS[1]);
    let dry = (height_m / DRY_M).clamp(0.0, 1.0) * DRY_K;
    let low = (1.0 - (height_m / LOW_M).clamp(0.0, 1.0)) * LOW_K;
    Some((n + b - dry + low).clamp(0.0, 1.0))
}

/// The multiplier on a green at a place: the stop its wetness gives, times
/// the patch's value. Ones where the biome is not green.
pub fn shade(p: Vec3, height_m: f32, biome: Biome) -> [f32; 3] {
    let Some(wet) = wetness(p, height_m, biome) else {
        return [1.0; 3];
    };
    let stop = if wet < DRY_EASE.1 {
        mix3(DRY, MEADOW, smoothstep(DRY_EASE.0, DRY_EASE.1, wet))
    } else {
        mix3(MEADOW, WOODS, smoothstep(WOODS_EASE.0, WOODS_EASE.1, wet))
    };
    let v = 1.0 - JITTER + 2.0 * JITTER * city_noise(p / JITTER_M, SALTS[2]);
    stop.map(|c| c * v)
}

/// The share of a place's cells that draw the flowered meadow: a green
/// meadow, thinning over [`FLOWER_WET`], where the patch noise is high.
pub fn flower_share(p: Vec3, height_m: f32, biome: Biome) -> f32 {
    let Some(wet) = wetness(p, height_m, biome) else {
        return 0.0;
    };
    let n = city_noise(p / FLOWER_M, SALTS[3]);
    smoothstep(FLOWER_BAND.0, FLOWER_BAND.1, n)
        * FLOWER_MOST
        * (1.0 - smoothstep(FLOWER_WET.0, FLOWER_WET.1, wet))
}

/// The shade a world draws at a place, eased by its strength: ones when the
/// world has no meadows.
pub fn shade_for(meadows: Option<Meadows>, p: Vec3, height_m: f32, biome: Biome) -> [f32; 3] {
    match meadows {
        Some(m) if m.strength > 0.0 => {
            shade(p, height_m, biome).map(|c| 1.0 + (c - 1.0) * m.strength.min(1.0))
        }
        _ => [1.0; 3],
    }
}

#[cfg(test)]
mod tests;
