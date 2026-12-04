//! Which cells grow a glowing flower (`lamps-and-lanterns` decision 8).
//!
//! Decided once, on the CPU, from the cell's exact key ([`crate::cell_key`]),
//! so the record that draws the flower and the bake that lights the ground
//! around it read one answer. The shader never rolls for it: a cell whose
//! record says it glows grows the flower, and its own roll only places and
//! turns it.

/// How bright a glowing flower is on the field's 0..15 scale: enough to light
/// its own cell faintly, and with a step across costing three levels
/// ([`crate::light::ACROSS`]) no further. It was 6 (about a cell and a half
/// of meadow) until the owner asked for a quarter of the brightness
/// (`night-lights-from-space`): the field's flood curve gives 0.41 at level 6
/// and 0.13 at level 3, the nearest whole level to a quarter.
pub const GLOW_FLOWER_LEVEL: u8 = 3;

/// A salt of its own, so which cells glow owes nothing to anything else
/// hashed off the same key.
const SALT: u32 = 0x6c6f_7766;

/// Whether the cell with this exact key grows a glowing flower, for a share
/// `chance` (0..1) of cells. Deterministic: the same key answers the same on
/// every machine and in every build of the set.
pub fn glows(key: u32, chance: f32) -> bool {
    // Murmur3's 32-bit finaliser, which spreads neighbouring keys - and a
    // cell's neighbours have neighbouring keys - across the whole range.
    let mut h = key ^ SALT;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    ((h >> 8) as f32 / (1u32 << 24) as f32) < chance
}

/// The glowing mushroom's head at night, linear RGB: the cool light the cap
/// burns with (`planet_surface.wgsl`'s `GLOW_HEAD_RGB`, generated from this),
/// and the body glow's colour (`glowing-mushrooms` design 10).
pub const GLOW_HEAD_RGB: [f32; 3] = [0.62, 1.0, 0.88];

/// The flower slot's salt in the clutter draw (`planet_surface.wgsl`,
/// `SALT_FLOWER`): where the glowing mushroom stands on its cell.
pub const SALT_FLOWER: u32 = 0x52;

/// A `glow-plant` record (`glowing-mushrooms` design 4): a glowing mushroom
/// picked, by its cell's exact key. It grows back
/// [`GLOW_PLANT_REGROW_DAYS`] after, out of sight.
pub const GLOW_PLANT_RECORD: &str = "glow-plant";
pub const GLOW_PLANT_SCHEMA: u32 = 1;
// Two game days, as a wild plant (`playtest-fixes-2026-11-25` 3; it was 8,
// over six hours of play).
pub const GLOW_PLANT_REGROW_DAYS: f64 = 2.0;

/// A `glow-plant` record's body.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct GlowPicked {
    /// The world day it was picked.
    pub day: f64,
}

impl GlowPicked {
    /// Whether its regrowth time has passed at `day`. A due pick still reads
    /// as picked until its cell is built out of sight (design 4).
    pub fn due_at(&self, day: f64) -> bool {
        day - self.day >= GLOW_PLANT_REGROW_DAYS
    }
}

/// Where a cell's glowing mushroom stands, as the clutter draw's flower slot
/// places it (`planet_surface.wgsl`): its stalk's foot and the cap's top,
/// body-local metres. `id` is the record's clutter id (`metadata.w`),
/// `axis` the cell's unit direction, `corners` its corner rays (`degree` of
/// them), `radius` the cap's (the body's plus the cell's height) and
/// `height_m` the flower's (`clutter_more.x`, `scatter.ron`'s
/// `flower_height_m`). What F is aimed at (`fruit-aim`).
pub fn glow_plant_point(
    id: u32,
    axis: glam::Vec3,
    corners: &[glam::Vec3],
    radius: f32,
    height_m: f32,
) -> (glam::Vec3, glam::Vec3) {
    use crate::scatter::roll;
    let degree = corners.len().max(1) as u32;
    let k = (roll(id, SALT_FLOWER + 1) * degree as f32) as u32;
    let f0 = 0.15 + 0.60 * roll(id, SALT_FLOWER + 2);
    let corner = corners
        .get(k.min(degree - 1) as usize)
        .copied()
        .unwrap_or(axis);
    let foot = (axis * (1.0 - f0) + corner * f0) * radius;
    // The cap rises 3 cm over the stalk's top.
    (foot, foot + axis * (height_m + 0.03))
}

/// The foliage pass's hash (`planet_visibility.wgsl`, `hash`): PCG's output
/// step, which the tree roll reads the low byte of.
pub fn shader_hash(x: u32) -> u32 {
    let mut h = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    (h >> 22) ^ h
}

/// Trees per 256 cells in each biome, by the biome's index
/// (`planet_gen::Biome`): the foliage pass's `density` up to generator
/// version 9 ([`TreeTable::V4`]).
pub const TREE_DENSITY: [(u32, u32); 5] = [(4, 115), (5, 34), (2, 13), (1, 13), (7, 2)];

/// Where a world's trees stand (`flora-v2` design 12.1): trees per 256 cells
/// in each biome, and which material codes of the record's word a tree may
/// stand on there, as bits. Part of the generator (`TerrainConfig::trees`):
/// a tree is a thing a player works and a `tree` record names its cell, so a
/// world keeps the table it was made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeTable {
    /// Per biome, `planet_gen::Biome` order: trees per 256 cells, 0..=255.
    pub density: [u32; 8],
    /// Per biome: bit `m` set where a tree stands on material code `m`.
    pub ground: [u32; 8],
}

/// The material codes a tree stands on in every biome: the three grasses.
const GRASS_CODES: u32 = 1 << 2 | 1 << 3 | 1 << 7;
/// The tundra's pine on its snow (code 6).
const SNOW_CODE: u32 = 1 << 6;
/// A beach's dry sand (code 1).
const SAND_CODE: u32 = 1 << 1;
/// A desert's sand (code 4): the beach's sand to a beach back's trees.
const DESERT_SAND_CODE: u32 = 1 << 4;

impl TreeTable {
    /// Versions 4 to 9: the Tenebris scatter rule at its own rates
    /// ([`TREE_DENSITY`]): a grass of any kind, or the tundra pine on snow.
    pub const V4: Self = Self {
        density: [0, 13, 13, 0, 115, 34, 0, 2],
        ground: [
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES | SNOW_CODE,
        ],
    };

    /// Version 10 (design 12.2): M13's mean densities (its `treeP` times
    /// 256), and the beach's sand stands the acacia.
    pub const V10: Self = Self {
        density: [0, 15, 82, 0, 141, 67, 0, 77],
        ground: [
            GRASS_CODES,
            GRASS_CODES | SAND_CODE,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES,
            GRASS_CODES | SNOW_CODE,
        ],
    };

    /// Version 15 (`mountain-ground` design 12): version 10's, and the
    /// mountains' turf stands firs at 60 in 256 below the tree line, thinned
    /// with altitude by the record's [`TREE_LINE_SHIFT`] field.
    pub const V15: Self = Self {
        density: [0, 15, 82, 0, 141, 67, 60, 77],
        ..Self::V10
    };

    /// Whether a finest cell stands a tree under this table: the foliage
    /// pass's rule, which reads the same numbers from the uniform
    /// ([`Self::packed`]).
    pub fn grows(&self, tree_id: u32, word: u32) -> bool {
        // A town's cleared footprint (bit 24), or a cell water stands on
        // ([`FLOODED_BIT`]).
        if (word >> 24) & 1 == 1 || (word >> FLOODED_BIT) & 1 == 1 {
            return false;
        }
        let material = word & 0xff;
        let biome = tree_biome(word) as usize;
        let (Some(&density), Some(&ground)) = (self.density.get(biome), self.ground.get(biome))
        else {
            return false;
        };
        // A beach's back on the desert's sand (render code 4) is the beach's
        // sand to its trees (design 12.13).
        let ground = if (word >> BEACH_BACK_BIT) & 1 == 1 && ground & SAND_CODE != 0 {
            ground | DESERT_SAND_CODE
        } else {
            ground
        };
        // The tree line (`mountain-ground` design 12): the record's thinning,
        // nought on every world before version 15, where this is `density`;
        // off the mountains, a forest edge's band (`intro-cutscene` 58).
        let density = word_density(density, word);
        material < 32 && (ground >> material) & 1 == 1 && shader_hash(tree_id) & 0xff < density
    }

    /// One biome's entry as the shader reads it, in the top half of the
    /// uniform's `plant_means[biome].w` (the low half is the fruit bits):
    /// bits 16..24 the density, bit 24 the sand, bit 25 the snow. Only the
    /// codes these tables use are packed: grass in every biome, so it is not.
    pub fn packed(&self, biome: usize) -> u32 {
        let density = self.density.get(biome).copied().unwrap_or(0).min(255);
        let ground = self.ground.get(biome).copied().unwrap_or(0);
        density << 16
            | u32::from(ground & SAND_CODE != 0) << 24
            | u32::from(ground & SNOW_CODE != 0) << 25
    }
}

/// The bit of a record's material word that says water stands on the cell
/// (`flora-v2` 12.11): the sea, a river, a pool. Nothing grows there: no tree, cactus or ground clutter. Set by the
/// app where it builds a record (`surface_code`, `reconcile_surface`); read
/// by [`TreeTable::grows`] and the visibility and surface passes. A draw-time
/// fact, never saved, so no generator version moves for it.
pub const FLOODED_BIT: u32 = 25;

/// The bit of a record's material word that says the cell is the dry
/// ground just behind a warm beach (`flora-v2` design 12.13, generator
/// version 12, `planet_gen::beach_back`): it stands the beach's trees, the
/// acacia, on its own ground. Set by the app's `surface_code`; read through
/// [`tree_biome`] here and by the visibility and surface passes. Derived
/// from the generator, never saved.
pub const BEACH_BACK_BIT: u32 = 16;

/// Where a record's material word carries the tree line's thinning
/// (`mountain-ground` design 12, generator version 15), four bits: how many
/// fifteenths of its biome's density is thinned away. Nought on every world
/// before version 15 and off the mountains. Set by the app's
/// `surface_code` from [`crate::mountain::tree_line`]; read by
/// [`TreeTable::grows`] and the visibility pass.
pub const TREE_LINE_SHIFT: u32 = 17;
/// The bit that says the tree a cell stands is krummholz, not a fir
/// (version 15, design 12).
pub const KRUMMHOLZ_BIT: u32 = 21;
/// Draw-time relief on a Mountains cell, every world (`mountain-ground`
/// design 10, 11, [`crate::mountain::relief`]): a neighbour stands 3 m over
/// it (scree), and no neighbour is more than a metre off (a flat).
pub const SCREE_BIT: u32 = 22;
pub const FLAT_BIT: u32 = 23;

/// A record's tree-line thinning, 0..=15.
pub fn tree_line_thin(word: u32) -> u32 {
    ((word >> TREE_LINE_SHIFT) & 0xf).min(15)
}

/// The Mountains biome's byte: the one biome whose bits 17 to 23 are the
/// tree line's, krummholz, scree and flat.
pub const MOUNTAINS_BIOME: u32 = 6;

/// Whether a record's word is a Mountains cell's, whose bits 17 to 23 are
/// the mountains' (`mountain-ground`); on any other cell they are a forest
/// edge's band (`intro-cutscene` design 58).
pub fn mountain_word(word: u32) -> bool {
    (word >> 8) & 0xff == MOUNTAINS_BIOME
}

/// The densities a forest edge's band level stands for (`intro-cutscene`
/// design 58), trees per 256: level nought is the table's own, 1 to 15
/// these, finer at the low end where a band's outliers are. Off the
/// mountains, in a record's bits 17 to 20 ([`TREE_LINE_SHIFT`]).
pub const EDGE_LEVELS: [u32; 16] = [0, 0, 2, 5, 9, 14, 20, 27, 35, 45, 57, 72, 90, 112, 140, 175];

/// Where a forest edge's band carries its other side's biome, three bits,
/// off the mountains (on a Mountains cell these are krummholz, scree and
/// flat).
pub const EDGE_OTHER_SHIFT: u32 = 21;

/// The band level nearest a density, 1..=15.
pub fn edge_level(density: f32) -> u32 {
    (1..16u32)
        .min_by(|&a, &b| {
            let da = (EDGE_LEVELS[a as usize] as f32 - density).abs();
            let db = (EDGE_LEVELS[b as usize] as f32 - density).abs();
            da.total_cmp(&db)
        })
        .unwrap_or(1)
}

/// A record's band level, 0..=15: nought on a Mountains cell or where the
/// cell is in no band.
pub fn edge_level_of(word: u32) -> u32 {
    if mountain_word(word) {
        0
    } else {
        (word >> TREE_LINE_SHIFT) & 0xf
    }
}

/// A band's other side, where the record is in one.
pub fn edge_other(word: u32) -> Option<u32> {
    (edge_level_of(word) != 0).then_some((word >> EDGE_OTHER_SHIFT) & 7)
}

/// The trees per 256 a record stands, from its biome's table `density`:
/// on a Mountains cell thinned by the tree line, elsewhere the band's level
/// where it is in one (the shaders' `tree_line_density`).
pub fn word_density(density: u32, word: u32) -> u32 {
    let field = tree_line_thin(word);
    if mountain_word(word) {
        density * (15 - field) / 15
    } else if field == 0 {
        density
    } else {
        EDGE_LEVELS[field as usize]
    }
}

/// Whether a record's krummholz bit is set: on a Mountains cell only.
pub fn krummholz(word: u32) -> bool {
    mountain_word(word) && (word >> KRUMMHOLZ_BIT) & 1 == 1
}

/// A tree past a forest's edge is young (`intro-cutscene` design 58): its
/// size times this. The shaders' `EDGE_SAPLING`.
pub const EDGE_SAPLING: f32 = 0.6;

/// Whether the tree `tree_id` on a record is a sapling: the cell is in a
/// band and the tree's roll is over its own biome's table `density`, so it
/// stands only because of the band.
pub fn sapling(density: u32, tree_id: u32, word: u32) -> bool {
    edge_level_of(word) != 0 && shader_hash(tree_id) & 0xff >= density
}

/// The biome a cell's trees are of (`flora-v2` design 12.13): the record's
/// biome byte, or the beach's (1) on a beach back ([`BEACH_BACK_BIT`]). The
/// density, the ground, the species and the fruit read it; everything else
/// reads the biome byte.
pub fn tree_biome(word: u32) -> u32 {
    if (word >> BEACH_BACK_BIT) & 1 == 1 {
        1
    } else {
        (word >> 8) & 0xff
    }
}

/// Whether a finest cell stands a tree (`tool-crafting` decision 3) under
/// the world's table: the foliage pass's rule (`planet_visibility.wgsl`,
/// `has_nearby_foliage`) on the CPU, so a tree the player sees is a tree the
/// player can work.
///
/// `tree_id` is the cell record's tree lane (`spare.x`); `word` its material
/// word (`metadata.y`): the material index in the low byte, the biome in the
/// next, and bit 24 set in a town's cleared footprint. The distance and
/// partition tests the shader adds decide only what is drawn this frame.
pub fn grows_tree(table: &TreeTable, tree_id: u32, word: u32) -> bool {
    table.grows(tree_id, word)
}

/// Whether a plant stands up out of a finest cell's ground: a tree the axe
/// has not felled (`tree_felled`), or a desert cactus, which is scenery and
/// never felled (`tree_kit::grows_cactus`). What the foliage pass draws
/// there, so a building is never set round one (`building-planner` design
/// 5: a site's piece is refused in its cell).
pub fn stands_plant(table: &TreeTable, tree_id: u32, word: u32, tree_felled: bool) -> bool {
    (grows_tree(table, tree_id, word) && !tree_felled)
        || crate::tree_kit::grows_cactus(tree_id, word)
}

/// [`stands_plant`] on a world's roster: its cacti (`intro-cutscene` 23y).
pub fn stands_plant_in(
    roster: &crate::flora_kit::Roster,
    table: &TreeTable,
    tree_id: u32,
    word: u32,
    tree_felled: bool,
) -> bool {
    (grows_tree(table, tree_id, word) && !tree_felled)
        || crate::tree_kit::grows_cactus_in(roster.cactus_density, tree_id, word)
}

// ---- Flora v2 (`flora-v2`): the per-biome looks and the plants' calendar ----

/// Flower colours a biome's flower heads are drawn in, as bits of
/// [`BiomeFlora::flowers`]; the shader's palette is in this order.
pub const FLOWER_RED: u32 = 1;
pub const FLOWER_YELLOW: u32 = 2;
pub const FLOWER_WHITE: u32 = 4;
pub const FLOWER_BLUE: u32 = 8;

/// What a biome's ground cover looks like (`flora-v2` design 3): the mockup's
/// biome table (`docs/mockups/foliage.html`, `BIOMES`) read onto the game's
/// eight biomes. Derived decoration only: nothing here decides a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomeFlora {
    /// Times `fern_chance`: how much more (or less) often a grassy cell grows
    /// a fern here.
    pub fern: f32,
    /// Times `mushroom_chance`.
    pub mushroom: f32,
    /// Which flower colours grow here, [`FLOWER_RED`] and the rest as bits.
    pub flowers: u32,
    /// Whether the trees drop their leaves in winter and turn in autumn.
    pub deciduous: bool,
    /// Red caps with white flecks, rather than brown.
    pub red_caps: bool,
}

/// [`BiomeFlora`] per biome, in `planet_gen::Biome` order: ocean, beach,
/// fields, desert, jungle, swamp, mountains, tundra.
pub const BIOME_FLORA: [BiomeFlora; 8] = [
    // Ocean: nothing grassy grows under the sea; white for a sandbar's flower.
    BiomeFlora {
        fern: 0.0,
        mushroom: 0.0,
        flowers: FLOWER_WHITE,
        deciduous: false,
        red_caps: false,
    },
    // Beach: dune grass with a few ferns, the savanna's yellow and white.
    BiomeFlora {
        fern: 0.3,
        mushroom: 0.0,
        flowers: FLOWER_YELLOW | FLOWER_WHITE,
        deciduous: true,
        red_caps: false,
    },
    // Fields: the temperate forest's four flowers, ferns and fly agarics.
    BiomeFlora {
        fern: 1.0,
        mushroom: 1.0,
        flowers: FLOWER_RED | FLOWER_YELLOW | FLOWER_WHITE | FLOWER_BLUE,
        deciduous: true,
        red_caps: true,
    },
    // Desert: no fern and no mushroom; a red bloom, rarely.
    BiomeFlora {
        fern: 0.0,
        mushroom: 0.0,
        flowers: FLOWER_RED,
        deciduous: false,
        red_caps: false,
    },
    // Jungle: ferns everywhere under the canopy, brown caps.
    BiomeFlora {
        fern: 3.5,
        mushroom: 1.2,
        flowers: FLOWER_RED | FLOWER_YELLOW,
        deciduous: false,
        red_caps: false,
    },
    // Swamp: the most mushrooms, groves that drop their leaves.
    BiomeFlora {
        fern: 1.0,
        mushroom: 2.0,
        flowers: FLOWER_WHITE | FLOWER_YELLOW,
        deciduous: true,
        red_caps: false,
    },
    // Mountains: the alpine meadow (`mountain-ground` design 8): gentian
    // (the kit's blue), edelweiss white, avens yellow and campion (the kit's
    // red), sedge in the fern slot and cushions in the mushroom slot.
    BiomeFlora {
        fern: 0.6,
        mushroom: 1.4,
        flowers: FLOWER_WHITE | FLOWER_BLUE | FLOWER_YELLOW | FLOWER_RED,
        deciduous: false,
        red_caps: false,
    },
    // Tundra: the taiga's brown caps, white and blue flowers, evergreen pines.
    BiomeFlora {
        fern: 0.3,
        mushroom: 1.0,
        flowers: FLOWER_WHITE | FLOWER_BLUE,
        deciduous: false,
        red_caps: false,
    },
];

/// The pixel tuft's three tones per biome, root to tip, as `0xRRGGBB`, in
/// `planet_gen::Biome` order (`flora-v2` design 1, 9.1). Read off the ground
/// the tufts stand on, as the approved mockup does (`foliage.html`,
/// `groundRamp`): the biome sheet's ground tile (0,0) in
/// `assets/tilesets/atlas.png` (the mountains' alpine turf (3,2), where its
/// grass is drawn, `mountain-ground` design 9), its texels sorted by luminance and cut in
/// thirds, each third's commonest colour. `planet_terrain`'s atlas test
/// recomputes this table off the committed file and fails on any difference.
pub const TUFT_RAMPS: [[u32; 3]; 8] = [
    [0xb8cba8, 0xcbd6b0, 0xcfdab3], // ocean: seabed sand
    [0xd8bf8e, 0xe2cb98, 0xe2cb98], // beach: dry shell sand (`sand-tiles`)
    [0x617741, 0x5f7841, 0xb8c25f], // fields: pasture grass
    [0xd39556, 0xdea464, 0xe6b373], // desert: pale sand (`sand-tiles`)
    [0x164a35, 0x194a35, 0x2f673a], // jungle: jungle grass
    [0x2b3831, 0x475230, 0x5e6634], // swamp: swamp moss
    [0x3a4632, 0x3a4632, 0x4b5a3b], // mountains: alpine turf (3,2) (`mountain-ground` 9)
    [0x536155, 0x637261, 0xe9eeec], // tundra: snowy moss
];

/// The mean colour of the three tiles the plants wear, per biome sheet, in
/// `planet_gen::Biome` order (`flora-v2` design 9.2): leaves (0,2), bark
/// (2,1) and stone (3,0). Each is the tile's mean LINEAR colour (the atlas is
/// sRGB, so the mean is taken after decoding), written as `0xRRGGBB` through
/// the shader's own `pow(1/2.2)`, so `rgb8` reads it back as that mean. A
/// plant is drawn part way from its texel toward this, the mockup's "one art
/// style". The same atlas test holds the table to the file.
pub const PLANT_MEANS: [[u32; 3]; 8] = [
    [0x87a78d, 0x48776a, 0x7ca499], // ocean
    [0xb3a378, 0x826e5d, 0xbc9f73], // beach
    [0x5f703c, 0x6c553e, 0xa6a5a4], // fields
    [0xb17b4e, 0x5d6c43, 0xb46546], // desert
    [0x33643d, 0x58492e, 0x2f3e3e], // jungle
    [0x565f3c, 0x5c5643, 0x5e654f], // swamp
    [0x7d8381, 0x807879, 0x596472], // mountains
    [0x687767, 0x73624e, 0x707d7b], // tundra
];

/// How much of a texel's own contrast a plant keeps (`flora-v2` design 9.2,
/// the mockup's `detail`): leaves and bushes, and the solids (trunks, twigs,
/// pebbles). `planet_surface.wgsl` carries the same pair.
pub const LEAF_DETAIL: f32 = 0.45;
pub const SOLID_DETAIL: f32 = 0.7;

/// The fruit that hang from the trees (`flora-v2` design 9.6), in the order
/// their bits in [`BIOME_FRUIT`] and the shader's `fruit_ramp` count them.
pub const FRUIT_KINDS: [&str; 9] = [
    "apple", "pear", "plum", "cherry", "mango", "papaya", "marula", "baobab", "pinecone",
];
/// Each fruit's three tones, dark to light, `0xRRGGBB`: the mockup's palette
/// (`docs/mockups/foliage/fruit_art.py`, `FRUIT`). The shader's `fruit_ramp`
/// is the same table, which a test holds.
pub const FRUIT_RAMPS: [[u32; 3]; 9] = [
    [0xa61e1f, 0xd12d41, 0xfa3a64], // apple
    [0xc56d25, 0xfaaf5c, 0xeab798], // pear
    [0x4f1d83, 0x7d2dbd, 0x9e3ba2], // plum
    [0x841c1d, 0xd12d41, 0xfa3a64], // cherry
    [0xd4462b, 0xfb902f, 0xfaaf5c], // mango
    [0xc56d25, 0xfe6420, 0xfb902f], // papaya
    [0xc56d25, 0xfaaf5c, 0xeab798], // marula
    [0xa09f91, 0xcfaa81, 0xeab798], // baobab
    [0x522b2f, 0x7d4636, 0xab8465], // pine cone
];
/// Which fruit a biome's trees bear, as bits of [`FRUIT_KINDS`], in
/// `planet_gen::Biome` order: the mockup's `FRUIT` table on the game's biomes
/// (recommendation taken, ask only with screenshots). The beach is the
/// savanna's stand-in, as for its tuft ramp; the swamp's fruit are forage
/// plants in the mockup, and phase 1's wild plants are the game's.
pub const BIOME_FRUIT: [u32; 8] = [
    0,               // ocean
    1 << 6 | 1 << 7, // beach: marula, baobab
    0b1111,          // fields: apple, pear, plum, cherry
    0,               // desert: no trees
    1 << 4 | 1 << 5, // jungle: mango, papaya
    0,               // swamp
    1 << 8,          // mountains: the firs' pine cones (`mountain-ground` design 12)
    1 << 8,          // tundra: pine cones
];

/// Where the seasons start and reach full strength, as the sine of the
/// latitude (`flora-v2` design 5): none in the tropics, full from about 27
/// degrees. `planet_surface.wgsl`'s `SEASON_TROPIC` is the same pair.
pub const SEASON_TROPIC: [f32; 2] = [0.12, 0.45];
/// Autumn colour: its peak in a place's own year (0 its midsummer) and the
/// half-width of its bump. `SEASON_TURN` in the shader.
pub const SEASON_TURN: [f32; 2] = [0.27, 0.15];
/// Bare branches, peaking at midwinter. `SEASON_BARE`.
pub const SEASON_BARE: [f32; 2] = [0.5, 0.13];
/// Dry grass, a little before midwinter and wider. `SEASON_STRAW`.
pub const SEASON_STRAW: [f32; 2] = [0.47, 0.22];
/// Fallen leaves on the ground (`flora-v2` design 9.4): they land from the
/// start of the turn to its peak (the first pair), lie through the bare
/// months, and are gone before spring (the second pair). `SEASON_LITTER`.
pub const SEASON_LITTER: [f32; 4] = [0.15, 0.27, 0.55, 0.68];
/// How much of the autumn fall still lies at midwinter: the mockup's winter
/// is 0.6 of its autumn. `LITTER_WINTER` in the shader.
pub const LITTER_WINTER: f32 = 0.6;

/// How far into each of the plants' seasonal looks a place is, each 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Season {
    /// Deciduous leaves turned gold and red.
    pub turn: f32,
    /// Deciduous leaves fallen.
    pub bare: f32,
    /// Grass dried to straw.
    pub straw: f32,
    /// Fallen leaves on the ground under deciduous trees.
    pub litter: f32,
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One at `at[0]` on the circle of the year, falling smoothly to nought
/// `at[1]` either side of it.
fn bump(x: f32, at: [f32; 2]) -> f32 {
    let d = (x - at[0]).abs();
    1.0 - smooth(0.0, at[1], d.min(1.0 - d))
}

/// The plants' season at a place (`flora-v2` design 5): one calendar for the
/// planet (`daylight::Clock::year_fraction`, which starts at the +Y
/// hemisphere's midsummer), half a year on across the equator, and fading out
/// toward the equator. `latitude_sin` is the place's direction's +Y.
pub fn season_at(year_fraction: f64, latitude_sin: f32) -> Season {
    let own = if latitude_sin < 0.0 {
        year_fraction + 0.5
    } else {
        year_fraction
    };
    let local = own.rem_euclid(1.0) as f32;
    let strength = smooth(SEASON_TROPIC[0], SEASON_TROPIC[1], latitude_sin.abs());
    Season {
        turn: strength * bump(local, SEASON_TURN),
        bare: strength * bump(local, SEASON_BARE),
        straw: strength * bump(local, SEASON_STRAW),
        litter: strength * litter(local),
    }
}

/// The fruit's salt in the tree draw (`planet_surface.wgsl`, `SALT_FRUIT`).
pub const SALT_FRUIT: u32 = 0x58;

/// Each fruit kind's good, by [`FRUIT_KINDS`] index (`flora-v2` design 12.5).
pub const FRUIT_GOODS: [&str; 9] = [
    "apple",
    "pear",
    "plum",
    "cherry",
    "mango",
    "papaya",
    "marula",
    "baobab",
    "pine-cone",
];

/// A `fruit` record (design 12.5): what a player took from a tree, by the
/// tree's cell key. Its fruit grows back [`FRUIT_REGROW_DAYS`] after.
pub const FRUIT_RECORD: &str = "fruit";
pub const FRUIT_SCHEMA: u32 = 1;
pub const FRUIT_REGROW_DAYS: f64 = 8.0;

/// A `fruit` record's body.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct FruitPicked {
    /// The world day it was last picked.
    pub day: f64,
    /// How many it gave.
    pub took: u16,
}

impl FruitPicked {
    /// Whether the tree's fruit is still gone at `day`.
    pub fn bare_at(&self, day: f64) -> bool {
        day - self.day < FRUIT_REGROW_DAYS
    }
}

/// What a tree has hanging now (design 12.5): its fruit kind (a
/// [`FRUIT_KINDS`] index) and how many of its four hanging fruit the season
/// keeps, or `None` for a tree that bears none. The tree draw's rule
/// (`planet_surface.wgsl`, the fruit part of the near tree) on the CPU, so
/// what a player picks is what hung there.
///
/// `axis` is the tree's unit direction, `radius` the body's (the draw's
/// `params.settings.x`), `fruit_chance` the scatter's.
pub fn hanging_fruit(
    tree_id: u32,
    biome: u32,
    axis: [f32; 3],
    radius: f32,
    year_fraction: f64,
    fruit_chance: f32,
) -> Option<(usize, u32)> {
    use crate::tree_kit::roll;
    let bits = BIOME_FRUIT.get(biome.min(7) as usize).copied().unwrap_or(0) & 0xffff;
    if bits == 0 || roll(tree_id, SALT_FRUIT) >= fruit_chance {
        return None;
    }
    // A patch is a forty-metre stretch of the body: neighbours bear alike.
    let grove = axis.map(|a| (a * radius / 40.0).floor() as i32 as u32);
    let p = shader_hash(
        grove[0].wrapping_mul(73_856_093)
            ^ grove[1].wrapping_mul(19_349_663)
            ^ grove[2].wrapping_mul(83_492_791),
    );
    let count = bits.count_ones();
    let mut pick = (p.wrapping_add(u32::from(roll(tree_id, SALT_FRUIT + 1) < 0.25))) % count;
    let mut which = 0;
    for q in 0..9 {
        if (bits >> q) & 1 == 1 {
            if pick == 0 {
                which = q;
                break;
            }
            pick -= 1;
        }
    }
    let cone = which == 8;
    let season = season_at(year_fraction, axis[1]);
    let keep = if cone {
        1.0
    } else {
        (0.85 + (1.01 - 0.85) * season.turn) * (1.0 - 0.92 * season.bare)
    };
    let hanging = (0..4u32)
        .filter(|item| roll(tree_id, SALT_FRUIT + 2 + item) < keep)
        .count() as u32;
    Some((which as usize, hanging))
}

/// Each near-tree model's fruit anchors, by `species.index() * VARIANTS +
/// variant`: built once, as the kit is.
fn model_anchors() -> &'static [Vec<[f32; 3]>] {
    use crate::tree_kit::{SPECIES, VARIANTS, build};
    static ANCHORS: std::sync::OnceLock<Vec<Vec<[f32; 3]>>> = std::sync::OnceLock::new();
    ANCHORS.get_or_init(|| {
        let mut all = vec![Vec::new(); SPECIES.len() * VARIANTS as usize];
        for s in SPECIES {
            for v in 0..VARIANTS {
                all[(s.index() * VARIANTS + v) as usize] = build(s, v).anchors;
            }
        }
        all
    })
}

/// Where the fruit [`hanging_fruit`] counts hang (`fruit-aim` decision 1):
/// each kept one's centre in body-local metres and a radius to hit it by.
/// The near tree draw's placement on the CPU: item k hangs from the model's
/// anchor `roll(SALT_FRUIT + 10 + k)`, placed in the tree's frame (the cell's
/// tangent, `tree_kit::pick`'s turn and size), a card `size` tall under it.
/// The radius adds 0.1 m for the sway this does not model.
///
/// `axis` is the tree's unit direction, `radius` the body's and `height` the
/// cell's cap, so the tree stands at `axis * (radius + height)`.
pub fn hanging_fruit_points(
    tree_id: u32,
    biome: u32,
    axis: [f32; 3],
    radius: f32,
    height: f32,
    year_fraction: f64,
    fruit_chance: f32,
) -> Vec<([f32; 3], f32)> {
    use crate::tree_kit::{VARIANTS, pick, roll};
    use glam::Vec3;
    let Some((which, _)) = hanging_fruit(tree_id, biome, axis, radius, year_fraction, fruit_chance)
    else {
        return Vec::new();
    };
    let Some(tree) = pick(tree_id, biome) else {
        return Vec::new();
    };
    let anchors = &model_anchors()[(tree.species.index() * VARIANTS + tree.variant) as usize];
    if anchors.is_empty() {
        return Vec::new();
    }
    let cone = which == 8;
    let season = season_at(year_fraction, axis[1]);
    let keep = if cone {
        1.0
    } else {
        (0.85 + (1.01 - 0.85) * season.turn) * (1.0 - 0.92 * season.bare)
    };
    let up = Vec3::from(axis).normalize_or(Vec3::Y);
    let reference = if up.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let tangent = reference.cross(up).normalize_or(Vec3::X);
    let bitangent = up.cross(tangent);
    let x = tangent * tree.turn.cos() + bitangent * tree.turn.sin();
    let z = x.cross(up);
    let base = up * (radius + height);
    (0..4u32)
        .filter(|k| roll(tree_id, SALT_FRUIT + 2 + k) < keep)
        .map(|k| {
            let at = ((roll(tree_id, SALT_FRUIT + 10 + k) * anchors.len() as f32) as usize)
                .min(anchors.len() - 1);
            let p = Vec3::from(anchors[at]);
            let top = base + (x * p.x + up * p.y + z * p.z) * tree.size;
            let size =
                if cone { 0.46 } else { 0.40 } * (0.9 + 0.3 * roll(tree_id, SALT_FRUIT + 30 + k));
            ((top - up * size * 0.5).to_array(), size * 0.5 + 0.1)
        })
        .collect()
}

/// Where snow lies on the trees' branches in winter (`flora-v2` design
/// 12.3): from no cover at 35 degrees of latitude (its sine) to full at 50.
pub const SNOW_COLD: [f32; 2] = [0.574, 0.766];

/// How much snow lies on a tree's branches at a place, 0..1: the season's
/// `bare` (midwinter) times the cold of the latitude. Decoration on a drawn
/// model, never a cell: the ground's snow stays the generator's. The tree
/// draw's `winter_cover` is the same lines.
pub fn winter_cover(year_fraction: f64, latitude_sin: f32) -> f32 {
    season_at(year_fraction, latitude_sin).bare
        * smooth(SNOW_COLD[0], SNOW_COLD[1], latitude_sin.abs())
}

/// The ground's season (`flora-v2` design 12.6): the dried-grass ochre a
/// grass texel's luminance is multiplied into, the frost it lifts toward, and
/// how far each is mixed in. `planet_surface.wgsl`'s `GROUND_*` constants are
/// the same numbers, which a test holds.
pub const GROUND_DRY: [f32; 3] = [1.25, 1.0, 0.45];
pub const GROUND_FROST: [f32; 3] = [0.80, 0.84, 0.90];
pub const GROUND_DRY_MIX: f32 = 0.6;
pub const GROUND_FROST_MIX: f32 = 0.45;

/// How the ground's grass stands at a place (design 12.6), each 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundSeason {
    /// Dried toward straw: through autumn and winter, gone by spring.
    pub dry: f32,
    /// A light rime: midwinter where it is cold.
    pub frost: f32,
}

/// The ground's season from the trees' calendar ([`season_at`]): `dry` the
/// larger of the straw and the bare months, `frost` the bare months times the
/// cold of the latitude ([`SNOW_COLD`]). None in the tropics. Draw-time only:
/// no cell changes.
pub fn ground_season(year_fraction: f64, latitude_sin: f32) -> GroundSeason {
    let s = season_at(year_fraction, latitude_sin);
    GroundSeason {
        dry: s.straw.max(s.bare),
        frost: s.bare * smooth(SNOW_COLD[0], SNOW_COLD[1], latitude_sin.abs()),
    }
}

/// How much of the year's fall lies on the ground at `local` (0 a place's
/// midsummer), 0..1: landing through autumn, thinned to [`LITTER_WINTER`] by
/// midwinter, gone before spring.
fn litter(local: f32) -> f32 {
    let [a, b, c, d] = SEASON_LITTER;
    let fall = smooth(a, b, local) * (1.0 - smooth(c, d, local));
    fall * (1.0 - (1.0 - LITTER_WINTER) * bump(local, SEASON_BARE))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cactus is no tree (it is never chopped), but it stands in its cell
    /// all the same, felled or not; a felled tree does not, and bare sand
    /// stands nothing (`building-planner`: a plant refuses a site's piece).
    #[test]
    fn a_cactus_stands_in_its_cell() {
        let desert_sand = 4 | 3 << 8;
        let cactus = (0..10_000u32)
            .find(|&id| crate::tree_kit::grows_cactus(id, desert_sand))
            .expect("a cactus on the desert's sand");
        let grass = 2 | 4 << 8;
        for table in [TreeTable::V4, TreeTable::V10] {
            assert!(!grows_tree(&table, cactus, desert_sand));
            assert!(stands_plant(&table, cactus, desert_sand, false));
            assert!(stands_plant(&table, cactus, desert_sand, true));
            assert!((0..10_000u32).any(|id| !stands_plant(&table, id, desert_sand, false)));
            // A town's cleared footprint stands nothing.
            assert!(!stands_plant(&table, cactus, desert_sand | 1 << 24, false));
            // A tree stands until it is felled.
            let tree = (0..10_000u32)
                .find(|&id| grows_tree(&table, id, grass))
                .expect("a tree on grass");
            assert!(stands_plant(&table, tree, grass, false));
            assert!(!stands_plant(&table, tree, grass, true));
        }
    }

    /// The share that glows is the chance asked for, over any run of keys,
    /// including a run of neighbouring ones.
    #[test]
    fn the_share_that_glows_is_the_chance() {
        for chance in [0.04_f32, 0.12, 0.5] {
            let keys = 200_000u32;
            let lit = (1_000_000..1_000_000 + keys)
                .filter(|&key| glows(key, chance))
                .count();
            let share = lit as f32 / keys as f32;
            assert!(
                (share - chance).abs() < chance * 0.05,
                "{share} for a chance of {chance}"
            );
        }
    }

    /// A smaller share keeps a subset of the cells a larger one chose: the
    /// owner's quarter (`night-lights-from-space`) thins the glowers, it
    /// does not move them.
    #[test]
    fn a_smaller_share_keeps_a_subset_of_the_glowers() {
        let keys = 1_000_000u32..1_200_000;
        let old: Vec<u32> = keys.clone().filter(|&k| glows(k, 0.04)).collect();
        let new: Vec<u32> = keys.filter(|&k| glows(k, 0.01)).collect();
        assert!(new.iter().all(|&k| glows(k, 0.04)));
        let share = new.len() as f32 / old.len() as f32;
        assert!(
            (share - 0.25).abs() < 0.02,
            "{share} of the old glowers stay"
        );
    }

    /// `glowing-mushrooms` design 5: once picks exist, which cells grow a
    /// glowing mushroom is part of a world, so the hash, its salt and the
    /// shipped chance (0.01, `column.ron`; `pbd-app`'s config test holds the
    /// file to it) are pinned by a digest over 10,000 sample keys. A change
    /// to any of them is made as `TreeTable` was: a per-version value in
    /// `TerrainConfig`, the old one carried for old worlds.
    #[test]
    fn which_cells_glow_is_pinned() {
        let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        for i in 0..10_000u32 {
            let key = i.wrapping_mul(2_654_435_761).wrapping_add(0x1234_5678);
            if glows(key, GLOW_CHANCE_SHIPPED) {
                lit += 1;
                for b in key.to_le_bytes() {
                    digest = (digest ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
        assert_eq!(SALT, 0x6c6f_7766);
        assert_eq!(
            (lit, digest),
            GLOW_DIGEST,
            "which cells grow a glowing mushroom moved: a new generator version"
        );
    }

    /// The shipped chance (`column.ron`'s `glow_flower_chance`).
    const GLOW_CHANCE_SHIPPED: f32 = 0.01;
    /// How many of the sample keys glow, and their digest.
    const GLOW_DIGEST: (u32, u64) = (111, 2_013_441_873_274_815_809);

    /// `glowing-mushrooms` design 3: what F is aimed at is where the flower
    /// slot draws the plant. The lines `glow_plant_point` mirrors are the
    /// shader's, and the point lies on the cap between the centre and the
    /// chosen corner, the stalk standing along the axis.
    #[test]
    fn the_mushroom_to_pick_is_where_the_draw_stands_it() {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        for line in [
            "const SALT_FLOWER: u32 = 0x52u;",
            "let k = u32(roll(id,SALT_FLOWER+1u)*f32(degree));",
            "let f0 = 0.15+0.60*roll(id,SALT_FLOWER+2u);",
            "let bottom = (axis*(1.-f0)+cell.corners[min(k,degree-1u)].xyz*f0)*radius;",
            "let h = params.clutter_more.x*fade;",
            "let top = tip+axis*0.03;",
        ] {
            assert!(
                shader.contains(line),
                "the flower slot no longer says `{line}`"
            );
        }
        let axis = glam::Vec3::new(0.0, 1.0, 0.0);
        let corners: Vec<glam::Vec3> = (0..6)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                glam::Vec3::new(a.cos() * 0.001, 1.0, a.sin() * 0.001).normalize()
            })
            .collect();
        for id in [1u32, 77, 9_001, 123_456_789] {
            let (foot, top) = glow_plant_point(id, axis, &corners, 2_400.0, 0.32);
            assert!((foot.length() - 2_400.0).abs() < 0.01);
            assert!(((top - foot) - axis * 0.35).length() < 1e-3);
            assert!(foot.x.hypot(foot.z) < 2.4 * 0.76, "inside the cap");
        }
    }

    /// Nothing glows at a chance of nought, everything at one, and a key
    /// answers the same every time it is asked.
    #[test]
    fn the_ends_and_the_same_answer_twice() {
        assert!((0..10_000).all(|key| !glows(key, 0.0)));
        assert!((0..10_000).all(|key| glows(key, 1.0)));
        for key in [0, 7, 1_328_120_728, u32::MAX - 1] {
            assert_eq!(glows(key, 0.04), glows(key, 0.04));
        }
    }

    /// The CPU's tree rule is the shader's: its hash and its densities, read
    /// off the shipped file (`tool-crafting` decision 3).
    #[test]
    fn the_tree_rule_is_the_foliage_pass_s() {
        // The shader's lines, transcribed below as `shader_rule`: each must
        // still be in both passes word for word, so the mirror is the
        // shader's own rule (`fishing-and-equipment` task 4, `flora-v2` 12.1).
        let lines = [
            "let roll = hash(cell.spare.x) & 0xffu;",
            "let material = cell.metadata.y & 0xffu;",
            "let back = ((cell.metadata.y >> BEACH_BACK_BIT) & 1u) == 1u;",
            "let biome = tree_biome(cell.metadata.y);",
            "if ((word >> BEACH_BACK_BIT) & 1u) == 1u { return 1u; }",
            "return (word >> 8u) & 0xffu;",
            "let entry = params.plant_means[min(biome, 7u)].w;",
            "let density = tree_line_density((entry >> 16u) & 0xffu, cell.metadata.y);",
            "let field = min((word >> TREE_LINE_SHIFT) & 0xfu, 15u);",
            "if ((word >> 8u) & 0xffu) == 6u { return density*(15u - field)/15u; }",
            "if field == 0u { return density; }",
            "return EDGE_LEVELS[field];",
            "let grass = material==2u || material==3u || material==7u;",
            "let sand = ((entry >> 24u) & 1u) == 1u && (material==1u || (back && material==4u));",
            "let pine = ((entry >> 25u) & 1u) == 1u && material==6u;",
            "let tree = (grass||sand||pine) && roll < density;",
            "if ((cell.metadata.y >> 24u) & 3u) != 0u { return false; }",
        ];
        for (name, shader) in [
            (
                "planet_visibility",
                include_str!("../../../assets/shaders/planet_visibility.wgsl"),
            ),
            (
                "planet_surface",
                include_str!("../../../assets/shaders/planet_surface.wgsl"),
            ),
        ] {
            for line in lines {
                assert!(shader.contains(line), "{name} no longer says `{line}`");
            }
            for literal in ["density = 115u", "density = 34u", "density = 13u"] {
                assert!(!shader.contains(literal), "{name} keeps `{literal}`");
            }
        }
        let visibility = include_str!("../../../assets/shaders/planet_visibility.wgsl");
        for line in [
            "var h = x*747796405u+2891336453u;",
            "h = ((h >> ((h >> 28u)+4u))^h)*277803737u;",
            "return (h>>22u)^h;",
        ] {
            assert!(
                visibility.contains(line),
                "the hash no longer says `{line}`"
            );
        }
        // The mirror, line for line.
        fn shader_rule(means_w: &[u32; 8], id: u32, word: u32) -> bool {
            if (word >> 24) & 3 != 0 {
                return false;
            }
            let roll = shader_hash(id) & 0xff;
            let material = word & 0xff;
            let back = (word >> BEACH_BACK_BIT) & 1 == 1;
            let biome = if back { 1 } else { (word >> 8) & 0xff };
            let entry = means_w[biome.min(7) as usize];
            let table = (entry >> 16) & 0xff;
            let field = ((word >> TREE_LINE_SHIFT) & 0xf).min(15);
            let density = if (word >> 8) & 0xff == 6 {
                table * (15 - field) / 15
            } else if field == 0 {
                table
            } else {
                EDGE_LEVELS[field as usize]
            };
            let grass = material == 2 || material == 3 || material == 7;
            let sand = (entry >> 24) & 1 == 1 && (material == 1 || (back && material == 4));
            let pine = (entry >> 25) & 1 == 1 && material == 6;
            (grass || sand || pine) && roll < density
        }
        // The uniform's lanes as the app packs them (the fruit in the low
        // half), against the CPU rule, for every biome and material code and
        // 10,000 cell ids, on both tables.
        for table in [TreeTable::V4, TreeTable::V10, TreeTable::V15] {
            let w: [u32; 8] = std::array::from_fn(|b| BIOME_FRUIT[b] | table.packed(b));
            for biome in 0..8u32 {
                for material in 0..16u32 {
                    for cleared in [
                        0,
                        1 << 24,
                        1 << FLOODED_BIT,
                        1 << BEACH_BACK_BIT,
                        1 << BEACH_BACK_BIT | 1 << FLOODED_BIT,
                        7 << TREE_LINE_SHIFT,
                        15 << TREE_LINE_SHIFT | 1 << KRUMMHOLZ_BIT,
                    ] {
                        let word = material | biome << 8 | cleared;
                        for id in 0..10_000u32 {
                            assert_eq!(
                                shader_rule(&w, id, word),
                                grows_tree(&table, id, word),
                                "{table:?} id {id} word {word:#x}"
                            );
                        }
                    }
                }
            }
        }
        // Version 9's rule is today's: about 5% of a field's grass stands a
        // tree, none of its sand, and a town's footprint none.
        let field = |material: u32| material | 2 << 8;
        let v4 = TreeTable::V4;
        let trees = (0..100_000u32)
            .filter(|&id| grows_tree(&v4, id, field(2)))
            .count();
        assert!((4_500..5_700).contains(&trees), "{trees}");
        assert!(!(0..10_000u32).any(|id| grows_tree(&v4, id, field(1))));
        assert!(!(0..10_000u32).any(|id| grows_tree(&v4, id, field(2) | 1 << 24)));
    }

    /// `flora-v2` 12.11: a cell water stands on grows no tree under any
    /// table, on any ground a tree stands on; the same word without the bit
    /// does.
    #[test]
    fn a_flooded_cell_stands_no_tree() {
        for table in [&TreeTable::V4, &TreeTable::V10] {
            for biome in 0..8u32 {
                for material in [1u32, 2, 3, 6, 7] {
                    let word = material | biome << 8;
                    let flooded = word | 1 << FLOODED_BIT;
                    assert!(!(0..10_000u32).any(|id| grows_tree(table, id, flooded)));
                }
            }
        }
        let beach_sand = 1 | 1 << 8;
        assert!((0..10_000u32).any(|id| grows_tree(&TreeTable::V10, id, beach_sand)));
    }

    /// Where trees stand under a table, folded: every biome, material code
    /// and cleared bit over 10,000 cell ids. A cell's id and word are pinned
    /// by the ground digests and the cell keys, so this pins where a world's
    /// trees stand.
    /// `mountain-ground` design 12: version 15's mountains stand trees on
    /// their turf below the tree line and none above it, on the CPU's rule;
    /// a version 14 range stands none, and krummholz is picked where the
    /// record says.
    #[test]
    fn mountains_stand_trees_to_a_tree_line_in_version_15() {
        let turf = 2 | 6 << 8;
        let grows = |table: &TreeTable, word: u32| {
            (0..20_000u32).filter(|&id| table.grows(id, word)).count()
        };
        assert_eq!(
            grows(&TreeTable::V10, turf),
            0,
            "an old range stands no tree"
        );
        assert_eq!(grows(&TreeTable::V4, turf), 0);
        let below = grows(&TreeTable::V15, turf);
        assert!(below > 3_000, "{below}");
        let m = crate::mountain::MountainGround::V15;
        let word = |alt: f32| {
            let (thin, k) = m.tree_line(alt);
            turf | thin << TREE_LINE_SHIFT | u32::from(k) << KRUMMHOLZ_BIT
        };
        let at_line = grows(&TreeTable::V15, word(145.0));
        assert!(at_line > 0 && at_line < below, "{at_line}");
        assert_eq!(grows(&TreeTable::V15, word(160.0)), 0, "above the line");
        assert_eq!(grows(&TreeTable::V15, word(200.0)), 0);
        let k = crate::tree_kit::pick_word(7, word(150.0)).unwrap();
        assert_eq!(k.species, crate::tree_kit::Species::Krummholz);
        let fir = crate::tree_kit::pick_word(7, word(120.0)).unwrap();
        assert_eq!(fir.species, crate::tree_kit::Species::Pine);
        assert!((0.55..=0.85).contains(&fir.size));
    }

    fn tree_digest(table: &TreeTable) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for biome in 0..8u32 {
            for material in 0..16u32 {
                for cleared in [0, 1 << 24] {
                    let word = material | biome << 8 | cleared;
                    for id in 0..10_000u32 {
                        let grows = u64::from(grows_tree(table, id, word));
                        hash = (hash ^ grows).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
            }
        }
        hash
    }

    /// Versions 4 to 9 stand their trees where they always stood (taken
    /// before version 10 landed, `flora-v2` 12.1), and version 10's are
    /// pinned as it lands. Integer arithmetic only: the same on every target.
    #[test]
    fn every_version_keeps_where_its_trees_stand() {
        assert_eq!(tree_digest(&TreeTable::V4), V4_TREE_DIGEST);
        assert_eq!(tree_digest(&TreeTable::V10), V10_TREE_DIGEST);
        // The same rule as the table this build shipped before, for versions
        // 4 to 9, read off `TREE_DENSITY`.
        for (biome, density) in TREE_DENSITY {
            assert_eq!(TreeTable::V4.density[biome as usize], density);
        }
        // And cell for cell the rule as this build had it before the table,
        // transcribed: the grasses, or the tundra pine on snow.
        let before = |id: u32, word: u32| {
            if (word >> 24) & 1 == 1 {
                return false;
            }
            let roll = shader_hash(id) & 0xff;
            let material = word & 0xff;
            let biome = (word >> 8) & 0xff;
            let grass = matches!(material, 2 | 3 | 7);
            let pine = biome == 7 && material == 6;
            let density = TREE_DENSITY
                .iter()
                .find(|(b, _)| *b == biome)
                .map_or(0, |(_, d)| *d);
            (grass || pine) && roll < density
        };
        for word in (0..8u32).flat_map(|b| (0..16u32).map(move |m| m | b << 8)) {
            for id in 0..10_000u32 {
                assert_eq!(grows_tree(&TreeTable::V4, id, word), before(id, word));
            }
        }
    }

    /// A beach's back (`flora-v2` 12.13, `BEACH_BACK_BIT`) stands the
    /// beach's trees on its own ground: the fields' dry grass, the jungle's
    /// grass and the desert's sand grow trees at the beach's rate, every one
    /// an acacia bearing the beach's fruit, and no cactus. Without the bit
    /// the same word is its biome's own; under the high water nothing.
    #[test]
    fn a_beach_back_stands_the_beach_s_acacias() {
        use crate::tree_kit::{Species, grows_cactus, pick};
        let table = TreeTable::V10;
        let back = 1 << BEACH_BACK_BIT;
        let beach_rate = (0..100_000u32)
            .filter(|&id| grows_tree(&table, id, 2 | 1 << 8))
            .count();
        for (biome, material) in [(2u32, 3u32), (4, 7), (3, 4)] {
            let word = material | biome << 8 | back;
            assert_eq!(tree_biome(word), 1);
            assert_eq!(tree_biome(word & !back), biome);
            let ids: Vec<u32> = (0..100_000u32)
                .filter(|&id| grows_tree(&table, id, word))
                .collect();
            assert_eq!(ids.len(), beach_rate, "biome {biome} material {material}");
            for &id in &ids {
                assert_eq!(pick(id, tree_biome(word)).unwrap().species, Species::Acacia);
            }
            assert!(!(0..10_000u32).any(|id| grows_cactus(id, word)));
            assert!(
                !(0..10_000u32).any(|id| grows_tree(&table, id, word | 1 << FLOODED_BIT)),
                "a tree under the high water"
            );
        }
        // The desert's sand without the bit stands cacti, not trees.
        assert!(!(0..10_000u32).any(|id| grows_tree(&table, id, 4 | 3 << 8)));
        assert!((0..10_000u32).any(|id| grows_cactus(id, 4 | 3 << 8)));
        // The fields without it keep their own density.
        let fields = (0..100_000u32)
            .filter(|&id| grows_tree(&table, id, 3 | 2 << 8))
            .count();
        assert!(fields > beach_rate * 3, "{fields} against {beach_rate}");
    }

    const V4_TREE_DIGEST: u64 = 16_944_701_438_888_284_610;
    const V10_TREE_DIGEST: u64 = 10_242_190_396_241_142_731;

    /// Version 10's forests are M13's: per 256 cells of grass, about its
    /// `treeP` times 256 by biome; the beach's dry sand stands acacias.
    #[test]
    fn version_10_grows_m13_s_forests() {
        let v10 = TreeTable::V10;
        let share = |biome: u32, material: u32| {
            (0..100_000u32)
                .filter(|&id| grows_tree(&v10, id, material | biome << 8))
                .count() as f32
                / 100_000.0
                * 256.0
        };
        for (biome, material, want) in [
            (2, 2, 82.0),
            (4, 3, 141.0),
            (5, 7, 67.0),
            (7, 2, 77.0),
            (7, 6, 77.0),
            (1, 1, 15.0),
        ] {
            let got = share(biome, material);
            assert!(
                (got - want).abs() < 2.0,
                "biome {biome} material {material}: {got} of 256"
            );
        }
        assert_eq!(
            share(3, 1),
            0.0,
            "a desert's sand stands cacti, never trees"
        );
        assert_eq!(share(2, 1), 0.0, "only the beach's sand stands a tree");
    }

    /// The fruit a player picks is the fruit the tree draw hangs: the lines
    /// `hanging_fruit` mirrors are the shader's, a fields tree bears one of
    /// its four kinds, neighbours mostly alike, and winter thins the crop.
    #[test]
    fn the_fruit_to_pick_is_the_fruit_the_draw_hangs() {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        for line in [
            "const SALT_FRUIT: u32 = 0x58u;",
            "let bits = params.plant_means[b].w & 0xffffu;",
            "if bits != 0u && anchors > 0u && roll(id,SALT_FRUIT) < params.flora_fall.w {",
            "let grove = vec3<i32>(floor(axis*params.settings.x/40.0));",
            "let p = hash(u32(grove.x)*73856093u ^ u32(grove.y)*19349663u ^ u32(grove.z)*83492791u);",
            "var pick = (p + select(0u, 1u, roll(id,SALT_FRUIT+1u) < 0.25)) % count;",
            "let keep = select(mix(0.85, 1.01, season.x)*(1.0-0.92*season.y), 1.0, cone);",
            "if roll(id,SALT_FRUIT+2u+item) < keep && !(f < 48u && tree_picked(id)) {",
            // Where each hangs (`fruit-aim`): `hanging_fruit_points`.
            "let reference = select(vec3(0.,1.,0.),vec3(1.,0.,0.),abs(axis.y)>0.95);",
            "t.x = tangent*cos(turn) + bitangent*sin(turn);",
            "t.z = cross(t.x, axis);",
            "return t.base + (t.x*p.x + t.up*p.y + t.z*p.z)*t.size;",
            "let at = min(u32(roll(id,SALT_FRUIT+10u+item)*f32(anchors)), anchors - 1u);",
            "let size = select(0.40, 0.46, cone)*(0.9+0.3*roll(id,SALT_FRUIT+30u+item));",
            "corners = array<vec3<f32>,4>(top-axis*size-dir*half_w,top-axis*size+dir*half_w,",
        ] {
            assert!(
                shader.contains(line),
                "the tree draw no longer says `{line}`"
            );
        }
        let axis = {
            let v = [0.6f32, 0.6, 0.53];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v.map(|x| x / l)
        };
        let (mut bearing, mut kinds) = (0, std::collections::BTreeSet::new());
        for id in 0..2_000u32 {
            if let Some((kind, n)) = hanging_fruit(id, 2, axis, 4_800.0, 0.27, 0.5) {
                bearing += 1;
                assert!(kind < 4, "a fields tree bears apple, pear, plum or cherry");
                assert!(n <= 4);
                kinds.insert(kind);
            }
        }
        assert!(
            (800..1_200).contains(&bearing),
            "about half bear: {bearing}"
        );
        assert!(kinds.len() <= 2, "one patch, one kind or two: {kinds:?}");
        assert_eq!(
            hanging_fruit(7, 5, axis, 4_800.0, 0.27, 1.0),
            None,
            "the swamp bears none"
        );
        let summer: u32 = (0..2_000u32)
            .filter_map(|id| hanging_fruit(id, 2, axis, 4_800.0, 0.0, 1.0))
            .map(|(_, n)| n)
            .sum();
        let winter: u32 = (0..2_000u32)
            .filter_map(|id| hanging_fruit(id, 2, axis, 4_800.0, 0.5, 1.0))
            .map(|(_, n)| n)
            .sum();
        assert!(
            winter * 4 < summer,
            "winter {winter} against summer {summer}"
        );
        let picked = FruitPicked { day: 10.0, took: 3 };
        assert!(picked.bare_at(17.9) && !picked.bare_at(18.0));
    }

    // The ground follows the trees' calendar (design 12.6): green in
    // summer and spring, dry through autumn and winter, frosted only in a
    // cold winter, never in the tropics; and the WGSL is the same numbers.

    /// Each fruit counted hangs somewhere on its tree (`fruit-aim`): as many
    /// points as `hanging_fruit` counts, in the crown, above the ground and
    /// within the model's reach of the trunk.
    #[test]
    fn each_counted_fruit_hangs_in_the_crown() {
        let axis = {
            let v = [0.6f32, 0.6, 0.53];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v.map(|x| x / l)
        };
        let (radius, height) = (4_800.0, 12.0);
        let mut seen = 0;
        for id in 0..400u32 {
            let Some((_, n)) = hanging_fruit(id, 2, axis, radius, 0.27, 0.5) else {
                assert!(hanging_fruit_points(id, 2, axis, radius, height, 0.27, 0.5).is_empty());
                continue;
            };
            let points = hanging_fruit_points(id, 2, axis, radius, height, 0.27, 0.5);
            assert_eq!(points.len() as u32, n, "tree {id}");
            for (p, r) in points {
                let p = glam::Vec3::from(p);
                let up = glam::Vec3::from(axis);
                let base = up * (radius + height);
                let rise = (p - base).dot(up);
                let across = (p - base - up * rise).length();
                assert!((0.3..14.0).contains(&rise), "tree {id}: {rise} m up");
                assert!(across < 8.0, "tree {id}: {across} m out");
                assert!((0.25..0.45).contains(&r));
                seen += 1;
            }
        }
        assert!(seen > 100, "{seen} fruit");
    }
    #[test]
    fn the_ground_follows_the_seasons() {
        let north_40 = 0.643;
        let summer = ground_season(0.0, north_40);
        assert!(summer.dry < 0.05 && summer.frost == 0.0, "{summer:?}");
        let autumn = ground_season(0.35, north_40);
        assert!(autumn.dry > 0.3 && autumn.frost == 0.0, "{autumn:?}");
        let winter = ground_season(0.5, north_40);
        assert!(winter.dry > 0.9, "{winter:?}");
        assert!(
            winter.frost > 0.1 && winter.frost < 0.6,
            "a light frost at 40: {winter:?}"
        );
        assert!(ground_season(0.5, 0.8).frost > 0.9, "full rime at 53");
        assert!(
            ground_season(0.75, north_40).dry < 0.05,
            "green again by spring"
        );
        let tropic = ground_season(0.5, 0.05);
        assert_eq!(
            (tropic.dry, tropic.frost),
            (0.0, 0.0),
            "no seasons on the equator"
        );
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        let v3 = |c: [f32; 3]| format!("vec3<f32>({:?}, {:?}, {:?})", c[0], c[1], c[2]);
        for line in [
            format!("const GROUND_DRY = {};", v3(GROUND_DRY)),
            format!("const GROUND_FROST = {};", v3(GROUND_FROST)),
            format!("const GROUND_DRY_MIX: f32 = {:?};", GROUND_DRY_MIX),
            format!("const GROUND_FROST_MIX: f32 = {:?};", GROUND_FROST_MIX),
            "return vec2(max(s.z, s.y), s.y*smoothstep(SNOW_COLD.x, SNOW_COLD.y, abs(radial.y)));"
                .to_string(),
        ] {
            assert!(shader.contains(&line), "the shader no longer says `{line}`");
        }
    }

    /// Snow lies on the branches only in a cold winter: none in summer, none
    /// at 30 degrees, full at midwinter past 50; and the tree draw's
    /// `winter_cover` reads the same numbers (design 12.3).
    #[test]
    fn snow_lies_on_branches_only_in_a_cold_winter() {
        let north_50 = 0.80;
        let midwinter = 0.5;
        assert!(winter_cover(midwinter, north_50) > 0.9);
        assert!(winter_cover(0.0, north_50) < 0.01, "midsummer");
        assert_eq!(
            winter_cover(midwinter, 0.5),
            0.0,
            "30 degrees is never snowy"
        );
        assert!(
            winter_cover(0.0, -north_50) > 0.9,
            "the south's winter is the north's summer"
        );
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        assert!(shader.contains(&format!(
            "const SNOW_COLD = vec2<f32>({:?}, {:?});",
            SNOW_COLD[0], SNOW_COLD[1]
        )));
        assert!(shader.contains(
            "return season_at(radial).y*smoothstep(SNOW_COLD.x, SNOW_COLD.y, abs(radial.y));"
        ));
    }

    /// Every biome has a tuft ramp that runs dark at the root to light at
    /// the tip, and its own flora row.
    #[test]
    fn every_biome_has_a_ramp_dark_to_light() {
        // The ramp is sorted by the mockup's own Rec. 709 luminance; the
        // table's colours are pinned to the atlas in `planet_terrain`.
        let luma = |c: u32| {
            let (r, g, b) = ((c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff);
            0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32
        };
        assert_eq!(TUFT_RAMPS.len(), 8);
        for ramp in TUFT_RAMPS {
            assert!(ramp.iter().all(|c| *c <= 0xff_ffff));
            assert!(
                luma(ramp[0]) <= luma(ramp[1]) && luma(ramp[1]) <= luma(ramp[2]),
                "{ramp:x?}"
            );
        }
    }

    /// The table's weights are weights, every biome grows some flower colour,
    /// and the desert grows no fern and no mushroom (the mockup's table).
    #[test]
    fn the_biome_table_is_the_mockups() {
        for row in BIOME_FLORA {
            assert!(row.fern >= 0.0 && row.mushroom >= 0.0);
            assert!(row.flowers != 0 && row.flowers <= 15);
        }
        let desert = BIOME_FLORA[3];
        assert_eq!((desert.fern, desert.mushroom), (0.0, 0.0));
        // The jungle has the most ferns, the swamp the most mushrooms.
        assert!(BIOME_FLORA.iter().all(|r| r.fern <= BIOME_FLORA[4].fern));
        assert!(
            BIOME_FLORA
                .iter()
                .all(|r| r.mushroom <= BIOME_FLORA[5].mushroom)
        );
        assert!(BIOME_FLORA[2].red_caps && BIOME_FLORA[2].deciduous);
        assert!(!BIOME_FLORA[4].deciduous && !BIOME_FLORA[7].deciduous);
    }

    /// Autumn a quarter-year after midsummer in the +Y hemisphere is spring
    /// across the equator; midwinter is bare in one and green in the other.
    #[test]
    fn the_hemispheres_have_opposite_seasons() {
        let north = season_at(0.27, 0.7);
        let south = season_at(0.27, -0.7);
        assert!(north.turn > 0.99, "{north:?}");
        assert!(south.turn < 0.01 && south.bare < 0.01, "{south:?}");
        let winter = season_at(0.5, 0.7);
        assert!(winter.bare > 0.99 && winter.straw > 0.9, "{winter:?}");
        let south_winter = season_at(0.0, -0.7);
        assert!(south_winter.bare > 0.99, "{south_winter:?}");
        // Midsummer: green everywhere.
        let summer = season_at(0.0, 0.7);
        assert_eq!((summer.turn, summer.bare, summer.straw), (0.0, 0.0, 0.0));
        assert_eq!(summer.litter, 0.0);
    }

    /// The leaves land through autumn, lie thinner at midwinter, and are
    /// gone by spring; none in the tropics.
    #[test]
    fn the_leaves_fall_in_autumn_and_are_gone_by_spring() {
        let at = |yf: f64| season_at(yf, 0.7).litter;
        assert!(at(0.10) < 0.01, "summer");
        assert!(at(0.27) > 0.99, "autumn's peak");
        assert!(at(0.20) > 0.1 && at(0.20) < at(0.27), "landing");
        assert!((at(0.5) - LITTER_WINTER).abs() < 0.02, "midwinter");
        assert!(at(0.72) < 0.01 && at(0.85) < 0.01, "spring");
        assert_eq!(season_at(0.27, 0.05).litter, 0.0);
        // The southern hemisphere's autumn is half a year on.
        assert!(season_at(0.77, -0.7).litter > 0.99);
    }

    /// Every fruit has a ramp and every bit a biome names is a fruit; the
    /// trees that bear none are the ones the mockup gives none.
    #[test]
    fn the_fruit_table_is_whole() {
        assert_eq!(FRUIT_KINDS.len(), FRUIT_RAMPS.len());
        for bits in BIOME_FRUIT {
            assert!(bits < 1 << FRUIT_KINDS.len());
        }
        assert_eq!(BIOME_FRUIT[2].count_ones(), 4);
        assert_eq!(BIOME_FRUIT[7], 1 << 8);
        assert_eq!(BIOME_FRUIT[5], 0);
        assert!(FRUIT_RAMPS.iter().flatten().all(|c| *c <= 0xff_ffff));
    }

    /// No seasons at the equator, all of them from about 27 degrees, and the
    /// year wraps without a seam.
    #[test]
    fn the_tropics_have_no_seasons_and_the_year_wraps() {
        for yf in [0.0, 0.27, 0.5, 0.75] {
            let s = season_at(yf, 0.05);
            assert_eq!((s.turn, s.bare, s.straw), (0.0, 0.0, 0.0));
        }
        let a = season_at(0.999_999, 0.8);
        let b = season_at(1.000_001, 0.8);
        assert!((a.straw - b.straw).abs() < 1e-4 && (a.turn - b.turn).abs() < 1e-4);
        let deep = season_at(0.5, 0.5);
        let half = season_at(0.5, 0.285);
        assert!(
            deep.bare > 0.99 && half.bare > 0.3 && half.bare < 0.7,
            "{half:?}"
        );
    }
}
