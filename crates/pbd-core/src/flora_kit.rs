//! Each world's flora (`intro-cutscene` design 23y): the species its trees
//! are and their shares per biome, its cacti, and its ground cover's looks,
//! as the generator's data (`TerrainConfig::flora`). CLAUDE.md: rosters are
//! explicit planet data, never a fallback across planets.
//!
//! [`Roster::TENEBRIS`] is today's tables by name, so no Tenebris tree,
//! tuft or cactus moves; [`crate::tree_kit::pick`] and the rest keep their
//! Tenebris meaning, and the `_in` rules take a roster.

use crate::flora::{
    BIOME_FLORA, BIOME_FRUIT, BiomeFlora, FLOWER_BLUE, FLOWER_RED, FLOWER_WHITE, FLOWER_YELLOW,
    PLANT_MEANS, TUFT_RAMPS,
};
use crate::tree_kit::{BIOME_TREES, CACTUS_DENSITY, Species};

/// Which flora a world grows: the generator names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloraKit {
    /// Tenebris's, today's.
    Tenebris,
    /// Sequoia's: giant redwoods, young redwoods and glowing mushrooms on
    /// tan sod, rust and tan ground cover, pink caps.
    Sequoia,
    /// Solaria's: orchard, blossom and parasol trees and their cover in a
    /// vibrant yellow-green.
    Solaria,
    /// A dead world's: no tree, no cactus.
    Barren,
}

/// The mushroom caps a world's ground cover grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caps {
    /// Brown, or red with white flecks where the biome says
    /// ([`BiomeFlora::red_caps`]): Tenebris's.
    Biome,
    /// Pale pink caps that glow at night (Sequoia, M41's 0xe89aaa).
    GlowingPink,
}

/// A world's flora.
#[derive(Clone, Copy, Debug)]
pub struct Roster {
    /// Per biome (`planet_gen::Biome` order), the tree species and their
    /// shares; at most [`MIX_SPECIES`] a biome.
    pub trees: [&'static [(Species, f32)]; 8],
    /// Desert cacti per 256 sand cells; nought for none.
    pub cactus_density: u32,
    /// What a tree at a tree line is (the record's krummholz bit), or the
    /// biome's own mix where `None`.
    pub krummholz: Option<Species>,
    /// The ground cover per biome: fern, mushroom, flowers, deciduous.
    pub biome_flora: [BiomeFlora; 8],
    /// The tufts' three tones per biome, read off the world's own sheets.
    pub tuft_ramps: [[u32; 3]; 8],
    /// The plants' tile means per biome (leaves, bark, stone), likewise.
    pub plant_means: [[u32; 3]; 8],
    /// The fruit the trees bear per biome, as bits of `FRUIT_KINDS`.
    pub fruit: [u32; 8],
    pub caps: Caps,
    /// How far over its base the tallest tree reaches, metres, at its
    /// largest size: the cull's bound round a tree (Tenebris's 15 m).
    pub reach_m: f32,
}

/// The most species one biome mixes: the shader's table holds four.
pub const MIX_SPECIES: usize = 4;

const fn bf(fern: f32, mushroom: f32, flowers: u32) -> BiomeFlora {
    BiomeFlora {
        fern,
        mushroom,
        flowers,
        deciduous: false,
        red_caps: false,
    }
}

impl Roster {
    /// Tenebris's, today's tables.
    pub const TENEBRIS: Roster = Roster {
        trees: BIOME_TREES,
        cactus_density: CACTUS_DENSITY,
        krummholz: Some(Species::Krummholz),
        biome_flora: BIOME_FLORA,
        tuft_ramps: TUFT_RAMPS,
        plant_means: PLANT_MEANS,
        fruit: BIOME_FRUIT,
        caps: Caps::Biome,
        reach_m: 15.0,
    };

    /// A dead world's: nothing stands, and its cover is Tenebris's (an
    /// airless world grows none of it anyway).
    pub const BARREN: Roster = Roster {
        trees: [&[]; 8],
        cactus_density: 0,
        krummholz: None,
        fruit: [0; 8],
        ..Roster::TENEBRIS
    };

    /// Sequoia's (after M41's `K.sequoia`): giant redwoods among young ones
    /// and giant glowing mushrooms in its groves, the sporewood's mushrooms
    /// thick in its jungles. No cacti, no fruit; ferns and pink caps under
    /// the redwoods, few flowers.
    pub const SEQUOIA: Roster = Roster {
        trees: [
            &[],
            &[(Species::Spire, 1.0)],
            &[
                (Species::Redwood, 0.3),
                (Species::Spire, 0.5),
                (Species::Glowcap, 0.2),
            ],
            &[],
            &[
                (Species::Glowcap, 0.45),
                (Species::Redwood, 0.25),
                (Species::Spire, 0.3),
            ],
            &[(Species::Spire, 0.6), (Species::Glowcap, 0.4)],
            &[(Species::Spire, 1.0)],
            &[(Species::Spire, 1.0)],
        ],
        cactus_density: 0,
        krummholz: None,
        biome_flora: [
            bf(0.0, 0.0, FLOWER_WHITE),
            bf(0.4, 0.4, FLOWER_WHITE),
            bf(1.6, 2.2, FLOWER_WHITE),
            bf(0.0, 0.0, 0),
            bf(1.0, 3.5, FLOWER_WHITE),
            bf(1.2, 2.5, FLOWER_WHITE),
            bf(0.6, 1.0, FLOWER_WHITE),
            bf(0.3, 0.8, FLOWER_WHITE),
        ],
        tuft_ramps: [
            [0xb8cba8, 0xcbd6b0, 0xcfdab3], // ocean: seabed sand
            [0xd8bf8e, 0xe2cb98, 0xe2cb98], // beach: dry shell sand
            [0xa9845a, 0xc6a06e, 0xdcbc86], // fields: umber_grove's tan sod
            [0x36353d, 0x39383f, 0x3f3e45], // desert: basalt wastes' ash
            [0x88a68f, 0x8cab91, 0x8dab92], // jungle: sporewood's mycelium
            [0xa9845a, 0xc6a06e, 0xdcbc86], // swamp: umber_grove's tan sod
            [0x3a4632, 0x3a4632, 0x4b5a3b], // mountains: alpine turf
            [0x536155, 0x637261, 0xe9eeec], // tundra: snowy moss
        ],
        plant_means: [
            [0x87a78d, 0x48776a, 0x7ca499],
            [0xb3a378, 0x826e5d, 0xbc9f73],
            [0xad633f, 0xa2664d, 0x536d6c],
            [0x673b32, 0x242030, 0x35343b],
            [0xae9f9b, 0x787d7a, 0x736b80],
            [0xad633f, 0xa2664d, 0x536d6c],
            [0x7d8381, 0x807879, 0x596472],
            [0x687767, 0x73624e, 0x707d7b],
        ],
        fruit: [0; 8],
        caps: Caps::GlowingPink,
        // The giant at its largest: 30 m times the size roll's 1.2.
        reach_m: 38.0,
    };

    /// Solaria's (after M41's `K.green`, a vibrant yellow-green by the
    /// owner's word, over the first teal): orchards,
    /// blossom and parasol trees in its meadows and jungles, Tenebris's
    /// cacti in its little desert and pines in its cold. The meadows'
    /// flowers in every colour; the orchards bear Tenebris's fruit.
    pub const SOLARIA: Roster = Roster {
        trees: [
            &[],
            &[(Species::Parasol, 1.0)],
            &[
                (Species::Orchard, 0.45),
                (Species::Blossom, 0.35),
                (Species::Parasol, 0.2),
            ],
            &[(Species::Cactus, 1.0)],
            &[
                (Species::Parasol, 0.45),
                (Species::Blossom, 0.3),
                (Species::Orchard, 0.25),
            ],
            &[(Species::Blossom, 0.6), (Species::Parasol, 0.4)],
            &[(Species::Orchard, 0.5), (Species::Parasol, 0.5)],
            &[(Species::Pine, 0.85), (Species::Birch, 0.15)],
        ],
        cactus_density: CACTUS_DENSITY,
        krummholz: None,
        biome_flora: [
            bf(0.0, 0.0, FLOWER_WHITE),
            bf(0.3, 0.0, FLOWER_YELLOW | FLOWER_WHITE),
            bf(
                1.0,
                0.8,
                FLOWER_RED | FLOWER_YELLOW | FLOWER_WHITE | FLOWER_BLUE,
            ),
            bf(0.0, 0.0, FLOWER_RED),
            bf(3.0, 1.0, FLOWER_RED | FLOWER_YELLOW | FLOWER_WHITE),
            bf(1.0, 1.5, FLOWER_WHITE | FLOWER_BLUE),
            bf(
                0.6,
                1.4,
                FLOWER_WHITE | FLOWER_BLUE | FLOWER_YELLOW | FLOWER_RED,
            ),
            bf(0.3, 1.0, FLOWER_WHITE | FLOWER_BLUE),
        ],
        tuft_ramps: [
            [0xb8cba8, 0xcbd6b0, 0xcfdab3],
            [0xd8bf8e, 0xe2cb98, 0xe2cb98],
            [0x4e8a14, 0x68a81c, 0x88c626],
            [0xd39556, 0xdea464, 0xe6b373],
            [0x4e8a14, 0x68a81c, 0x88c626],
            [0x4e8a14, 0x68a81c, 0x88c626],
            [0x3a4632, 0x3a4632, 0x4b5a3b],
            [0x536155, 0x637261, 0xe9eeec],
        ],
        plant_means: [
            [0x87a78d, 0x48776a, 0x7ca499],
            [0xb3a378, 0x826e5d, 0xbc9f73],
            [0x6da22a, 0x91949a, 0x76728c],
            [0xb17b4e, 0x5d6c43, 0xb46546],
            [0x6da22a, 0x91949a, 0x76728c],
            [0x6da22a, 0x91949a, 0x76728c],
            [0x7d8381, 0x807879, 0x596472],
            [0x687767, 0x73624e, 0x707d7b],
        ],
        fruit: [0, 0, 0b1111, 0, 1 << 4 | 1 << 5, 0, 0b0011, 1 << 8],
        caps: Caps::Biome,
        reach_m: 15.0,
    };

    /// A biome's mix as the shader's table holds it: x the species count
    /// and the species, four bits each over the count's four; y, z, w the
    /// first three cumulative shares as f32 bits. A tree takes the first
    /// species whose cumulative share its roll is under, else the last.
    pub fn packed_mix(&self, biome: usize) -> [u32; 4] {
        let mix = self.trees[biome];
        let mut out = [0u32; 4];
        out[0] = mix.len() as u32;
        for (k, (s, _)) in mix.iter().enumerate() {
            out[0] |= s.index() << (4 + 4 * k);
        }
        for (k, c) in self.cumulative(biome).iter().take(3).enumerate() {
            out[1 + k] = c.to_bits();
        }
        out
    }

    /// A biome's cumulative shares, each over the total, summed in f32 in
    /// order (the shader compares against exactly these).
    pub fn cumulative(&self, biome: usize) -> Vec<f32> {
        let mix = self.trees[biome];
        let total: f32 = mix.iter().map(|(_, w)| w).sum();
        let mut run = 0.0f32;
        mix.iter()
            .map(|(_, w)| {
                run += w;
                run / total
            })
            .collect()
    }

    /// The species a roll picks in a biome, by [`Self::cumulative`].
    pub fn species_at(&self, biome: usize, r: f32) -> Option<Species> {
        let mix = *self.trees.get(biome)?;
        let last = mix.last()?.0;
        Some(
            self.cumulative(biome)
                .iter()
                .zip(mix)
                .find(|(c, _)| r < **c)
                .map_or(last, |(_, (s, _))| *s),
        )
    }
}

impl FloraKit {
    pub fn roster(self) -> &'static Roster {
        match self {
            FloraKit::Tenebris => &Roster::TENEBRIS,
            FloraKit::Sequoia => &Roster::SEQUOIA,
            FloraKit::Solaria => &Roster::SOLARIA,
            FloraKit::Barren => &Roster::BARREN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree_kit::{SPECIES, pick, pick_in};

    #[test]
    fn tenebris_s_roster_picks_today_s_trees() {
        for biome in 0..9u32 {
            for id in 0..20_000u32 {
                assert_eq!(
                    pick_in(&Roster::TENEBRIS, id, biome),
                    pick(id, biome),
                    "tree {id} in biome {biome}"
                );
            }
        }
    }

    #[test]
    fn every_roster_fits_the_shader_s_table() {
        for kit in [
            FloraKit::Tenebris,
            FloraKit::Sequoia,
            FloraKit::Solaria,
            FloraKit::Barren,
        ] {
            let r = kit.roster();
            for (b, mix) in r.trees.iter().enumerate() {
                assert!(mix.len() <= MIX_SPECIES, "{kit:?} biome {b}");
                assert!(mix.iter().all(|(s, w)| *w > 0.0 && SPECIES.contains(s)));
                let x = r.packed_mix(b)[0];
                assert_eq!(x & 0xf, mix.len() as u32);
            }
            assert!(r.reach_m >= 15.0);
        }
    }

    #[test]
    fn each_visited_world_grows_its_own_species_only() {
        use Species::*;
        let tenebris = [Oak, Birch, Kapok, Palm, Acacia, Pine, Willow, Krummholz];
        for (b, mix) in Roster::SEQUOIA.trees.iter().enumerate() {
            for (s, _) in *mix {
                assert!(
                    matches!(s, Redwood | Spire | Glowcap),
                    "Sequoia's biome {b} grows {s:?}"
                );
            }
        }
        // Solaria's warm biomes grow only its own; its desert and cold keep
        // Tenebris's cacti and pines (its sheets are Tenebris's there).
        for b in [1, 2, 4, 5, 6] {
            for (s, _) in Roster::SOLARIA.trees[b] {
                assert!(!tenebris.contains(s), "Solaria's biome {b} grows {s:?}");
            }
        }
        assert!(Roster::BARREN.trees.iter().all(|m| m.is_empty()));
        assert_eq!(Roster::BARREN.cactus_density, 0);
        assert_eq!(Roster::SEQUOIA.cactus_density, 0);
    }
}
