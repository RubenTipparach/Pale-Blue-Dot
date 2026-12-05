//! The detailed trees (`flora-v2` design 10): the approved M13 mockup's
//! parametric trunks, branches and leaf cards (`docs/mockups/foliage.html`,
//! `branchTree`, `TREE_BUILD`, `leafCard`), ported line for line, four
//! seeded variants a species, and packed with their baked impostors
//! ([`crate::tree_bake`]) into the one buffer the planet shader pulls them
//! from.
//!
//! A tree's species, variant, turn and size are decoration picked at draw
//! time from the tree's own id ([`pick`]): where a tree stands and whether a
//! cell can be chopped stay [`crate::flora::grows_tree`]'s, untouched.

use crate::flora::shader_hash;

/// The species the game's biomes grow, in the order of the near draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Oak,
    Birch,
    Kapok,
    Palm,
    Acacia,
    Pine,
    Willow,
    Cactus,
    /// Wind-bent stunted conifer at a mountain's tree line (`mountain-ground`
    /// design 12): the pine's own trunk, whorls and needle sprays, stunted
    /// to a mat that reaches to the lee, and in one variant a flag tree.
    Krummholz,
    // `intro-cutscene` design 23y: the visited worlds' own, baked to glTF by
    // `tools/art/flora_kits.py` ([`crate::tree_glb`]). Added after
    // today's nine, so no index moves; the near draw's species field is
    // four bits, so sixteen at most.
    /// Sequoia's giant redwood: a flared bole about two cells across, bare
    /// for 16 to 24 m, a rust crown in five tapering tiers.
    Redwood,
    /// Sequoia's young redwood, 7 to 11 m, rust tiers from low down.
    Spire,
    /// Sequoia's giant pale mushroom and two smaller, their pink caps
    /// glowing at night.
    Glowcap,
    /// Solaria's round yellow-green fruit tree.
    Orchard,
    /// Solaria's spreading garden tree, yellow-green with lilac flowers.
    Blossom,
    /// Solaria's tall slender garden tree with a flat yellow-green canopy.
    Parasol,
}

/// The species baked to glTF rather than built here.
pub const BAKED_SPECIES: [Species; 6] = [
    Species::Redwood,
    Species::Spire,
    Species::Glowcap,
    Species::Orchard,
    Species::Blossom,
    Species::Parasol,
];

pub const SPECIES: [Species; 15] = [
    Species::Oak,
    Species::Birch,
    Species::Kapok,
    Species::Palm,
    Species::Acacia,
    Species::Pine,
    Species::Willow,
    Species::Cactus,
    Species::Krummholz,
    Species::Redwood,
    Species::Spire,
    Species::Glowcap,
    Species::Orchard,
    Species::Blossom,
    Species::Parasol,
];
/// Variants built per species, as the mockup builds (`VARS = 4`).
pub const VARIANTS: u32 = 4;

impl Species {
    pub fn index(self) -> u32 {
        SPECIES.iter().position(|s| *s == self).unwrap() as u32
    }
    /// The mockup's key, whose length seeds the variants.
    pub fn name(self) -> &'static str {
        match self {
            Species::Oak => "oak",
            Species::Birch => "birch",
            Species::Kapok => "kapok",
            Species::Palm => "palm",
            Species::Acacia => "acacia",
            Species::Pine => "pine",
            Species::Willow => "willow",
            Species::Cactus => "cactus",
            Species::Krummholz => "krummholz",
            Species::Redwood => "redwood",
            Species::Spire => "spire",
            Species::Glowcap => "glowcap",
            Species::Orchard => "orchard",
            Species::Blossom => "blossom",
            Species::Parasol => "parasol",
        }
    }
}

/// Where a tree's texture comes from: a tile of the atlas (`planet_terrain`'s
/// sheet order, the tile's column and row), or one of the kit's own tiles
/// ([`KIT_TILES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tex {
    Atlas { sheet: u32, col: u32, row: u32 },
    Kit(u32),
}

impl Tex {
    /// The shader's word: bit 31 for an atlas tile, then sheet, column, row.
    pub fn word(self) -> u32 {
        match self {
            Tex::Atlas { sheet, col, row } => 1 << 31 | sheet << 8 | col << 4 | row,
            Tex::Kit(k) => k,
        }
    }
}

/// The kit's own 32 x 32 tiles, the textures the trees wear that the atlas
/// does not hold, by their asset path under `assets/`.
pub const KIT_TILES: [&str; 4] = [
    "textures/settlement/leaves.png",
    "textures/flora/needles_ramp.png",
    "textures/flora/bark_birch.png",
    "textures/flora/bark_palm.png",
];
const LEAVES: Tex = Tex::Kit(0);
const NEEDLES: Tex = Tex::Kit(1);
const BARK_BIRCH: Tex = Tex::Kit(2);
const BARK_PALM: Tex = Tex::Kit(3);
// Atlas sheets (`planet_terrain::TILESETS`, sorted names).
const DESERT: u32 = 3;
const FIELDS: u32 = 4;
const JUNGLE: u32 = 6;
const REDWOOD: u32 = 10;
const SWAMP: u32 = 12;
// Sequoia's and Solaria's own sheets (`intro-cutscene` design 23y).
const UMBER: u32 = 14;
const VERDIGRIS: u32 = 15;
const fn tile(sheet: u32, col: u32, row: u32) -> Tex {
    Tex::Atlas { sheet, col, row }
}
const fn bark_of(sheet: u32) -> Tex {
    Tex::Atlas {
        sheet,
        col: 2,
        row: 1,
    }
}
const fn leaves_of(sheet: u32) -> Tex {
    Tex::Atlas {
        sheet,
        col: 0,
        row: 2,
    }
}

/// A species' look (the mockup's `SPECIES`): its bark and leaf textures,
/// the pixel mask its cards are cut by (`maskOf`: 1 leaves on a twig, 2 a
/// needle spray, 4 a frond), whether it drops its leaves, and whether its
/// leaves wear the savanna's dry olive (`RAMPS.savannaLeaf`).
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub bark: Tex,
    pub leaf: Option<Tex>,
    pub mask: u32,
    pub deciduous: bool,
    pub olive: bool,
    /// Its crown burns at night (Sequoia's glowing caps, design 23y).
    pub glow: bool,
}

/// The card mask that keeps every texel: a mushroom's cap, a solid dome
/// rather than cut cards (`planet_surface.wgsl`'s `leaf_mask`).
pub const SOLID_MASK: u32 = 5;

pub fn look(s: Species) -> Look {
    let l = |bark, leaf, mask, deciduous| Look {
        bark,
        leaf: Some(leaf),
        mask,
        deciduous,
        olive: false,
        glow: false,
    };
    match s {
        Species::Oak => l(bark_of(FIELDS), leaves_of(FIELDS), 1, true),
        Species::Birch => l(BARK_BIRCH, LEAVES, 1, true),
        Species::Kapok => l(bark_of(JUNGLE), leaves_of(JUNGLE), 1, false),
        Species::Palm => l(BARK_PALM, leaves_of(JUNGLE), 4, false),
        Species::Acacia => Look {
            olive: true,
            ..l(bark_of(FIELDS), LEAVES, 1, false)
        },
        Species::Pine | Species::Krummholz => l(bark_of(REDWOOD), NEEDLES, 2, false),
        Species::Willow => l(bark_of(SWAMP), leaves_of(SWAMP), 4, true),
        Species::Cactus => Look {
            bark: bark_of(DESERT),
            leaf: None,
            mask: 0,
            deciduous: false,
            olive: false,
            glow: false,
        },
        Species::Redwood | Species::Spire => l(tile(UMBER, 2, 1), tile(UMBER, 0, 2), 2, false),
        Species::Glowcap => Look {
            glow: true,
            ..l(tile(UMBER, 1, 1), tile(UMBER, 1, 2), SOLID_MASK, false)
        },
        Species::Orchard => l(tile(VERDIGRIS, 2, 1), tile(VERDIGRIS, 0, 2), 1, false),
        Species::Blossom => l(tile(VERDIGRIS, 2, 1), tile(VERDIGRIS, 1, 2), 1, false),
        Species::Parasol => l(tile(VERDIGRIS, 2, 1), tile(VERDIGRIS, 0, 2), 4, false),
    }
}

/// Each biome's species and their shares (the mockup's `BIOMES[...].trees`
/// on the game's biomes, design 10.1), in `planet_gen::Biome` order: ocean,
/// beach, fields, desert, jungle, swamp, mountains, tundra. The desert's
/// cacti are scenery ([`grows_cactus`]); the rest stand on `grows_tree`'s
/// cells.
pub const BIOME_TREES: [&[(Species, f32)]; 8] = [
    &[],
    &[(Species::Acacia, 1.0)],
    &[(Species::Oak, 0.6), (Species::Birch, 0.4)],
    &[(Species::Cactus, 1.0)],
    &[(Species::Kapok, 0.55), (Species::Palm, 0.45)],
    &[(Species::Willow, 0.75), (Species::Birch, 0.25)],
    // Mountains (`mountain-ground` design 12): firs, the taiga pine scaled
    // to 5 to 8 m ([`pick`]); krummholz where the record's bit says.
    &[(Species::Pine, 1.0)],
    &[(Species::Pine, 0.85), (Species::Birch, 0.15)],
];

/// The surface pass's `roll`: one decision about one cell, 0..1.
pub fn roll(id: u32, salt: u32) -> f32 {
    (shader_hash(id ^ salt.wrapping_mul(2_654_435_761)) & 0xff_ffff) as f32 / 16_777_216.0
}
pub const SALT_SPECIES: u32 = 0x59;
pub const SALT_VARIANT: u32 = 0x5a;
pub const SALT_TURN: u32 = 0x5b;
pub const SALT_SIZE: u32 = 0x5c;
pub const SALT_CACTUS: u32 = 0x5d;

/// Cacti per 256 desert sand cells (design 10.1): the mockup's desert `treeP`
/// 0.07 times its cactus share 0.8, about 14 in 256 of its cells on its
/// forest weighting; 8 here, where every sand cell is eligible.
pub const CACTUS_DENSITY: u32 = 8;

/// Whether a desert cell grows a cactus: scenery drawn by the tree draw, not
/// a tree (`grows_tree` stays false, so it cannot be chopped). `tree_id` and
/// `word` are the record's, as for `grows_tree`.
pub fn grows_cactus(tree_id: u32, word: u32) -> bool {
    // Nor on a beach's back, which stands the beach's acacias (`flora-v2`
    // 12.13).
    if (word >> 24) & 1 == 1 || (word >> crate::flora::BEACH_BACK_BIT) & 1 == 1 {
        return false;
    }
    let material = word & 0xff;
    let biome = (word >> 8) & 0xff;
    biome == 3
        && (material == 1 || material == 4)
        && shader_hash(tree_id ^ SALT_CACTUS) & 0xff < CACTUS_DENSITY
}

/// What the draw makes of a tree: its species, variant (0..4), turn about
/// the up axis (radians) and size (the mockup's 0.85..1.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub species: Species,
    pub variant: u32,
    pub turn: f32,
    pub size: f32,
}

/// The tree a cell stands, from its id and biome: decoration, derived at
/// draw time (design 10.1). None where the biome grows no tree.
pub fn pick(tree_id: u32, biome: u32) -> Option<Pick> {
    let mix = BIOME_TREES.get(biome as usize)?;
    let total: f32 = mix.iter().map(|(_, w)| w).sum();
    if mix.is_empty() {
        return None;
    }
    let mut at = roll(tree_id, SALT_SPECIES) * total;
    let mut species = mix[mix.len() - 1].0;
    for (s, w) in mix.iter() {
        if at < *w {
            species = *s;
            break;
        }
        at -= w;
    }
    Some(Pick {
        species,
        variant: ((roll(tree_id, SALT_VARIANT) * VARIANTS as f32) as u32).min(VARIANTS - 1),
        turn: roll(tree_id, SALT_TURN) * std::f32::consts::TAU,
        size: size_in(biome, roll(tree_id, SALT_SIZE)),
    })
}

/// A tree's size from its roll, by its biome: the mockup's 0.85..1.2, and a
/// mountain's fir 0.55..0.85, the pine's 8.5 to 10 m brought to 5 to 8 m
/// (`mountain-ground` design 12). The shaders' `tree_size`.
pub fn size_in(biome: u32, r: f32) -> f32 {
    if biome == MOUNTAINS {
        0.55 + r * 0.3
    } else {
        0.85 + r * 0.35
    }
}
const MOUNTAINS: u32 = 6;

/// The krummholz's turn: one way for every tree, the lee of the prevailing
/// wind in the cell's own frame, give or take a little (design 12).
pub fn krummholz_turn(r: f32) -> f32 {
    (r - 0.5) * 0.6
}

/// The tree a record stands, from its id and material word: [`pick`] on the
/// tree's biome, or krummholz where the word's [`crate::flora::KRUMMHOLZ_BIT`]
/// says (version 15's tree line).
pub fn pick_word(tree_id: u32, word: u32) -> Option<Pick> {
    let biome = crate::flora::tree_biome(word);
    let p = pick(tree_id, biome)?;
    if crate::flora::krummholz(word) {
        return Some(Pick {
            species: Species::Krummholz,
            turn: krummholz_turn(roll(tree_id, SALT_TURN)),
            size: 0.85 + roll(tree_id, SALT_SIZE) * 0.35,
            ..p
        });
    }
    Some(p)
}

/// [`pick`] on a world's roster (`intro-cutscene` design 23y): the species
/// by the roster's cumulative shares, which the shaders' `tree_species`
/// reads from the same table. On Tenebris's roster it is [`pick`].
pub fn pick_in(roster: &crate::flora_kit::Roster, tree_id: u32, biome: u32) -> Option<Pick> {
    let species = roster.species_at(biome as usize, roll(tree_id, SALT_SPECIES))?;
    Some(Pick {
        species,
        variant: ((roll(tree_id, SALT_VARIANT) * VARIANTS as f32) as u32).min(VARIANTS - 1),
        turn: roll(tree_id, SALT_TURN) * std::f32::consts::TAU,
        size: size_in(biome, roll(tree_id, SALT_SIZE)),
    })
}

/// [`pick_word`] on a world's roster: its krummholz at a tree line, where
/// it has one, and a sapling past a forest's edge (`intro-cutscene` design
/// 58: [`crate::flora::sapling`] on the world's tree `table`), as the
/// shaders' `tree_frame` sizes it.
pub fn pick_word_in(
    roster: &crate::flora_kit::Roster,
    table: &crate::flora::TreeTable,
    tree_id: u32,
    word: u32,
) -> Option<Pick> {
    let biome = crate::flora::tree_biome(word);
    let mut p = pick_in(roster, tree_id, biome)?;
    let own = table.density.get(biome as usize).copied().unwrap_or(0);
    if crate::flora::sapling(own, tree_id, word) {
        p.size *= crate::flora::EDGE_SAPLING;
    }
    if let Some(k) = roster.krummholz
        && crate::flora::krummholz(word)
    {
        return Some(Pick {
            species: k,
            turn: krummholz_turn(roll(tree_id, SALT_TURN)),
            size: 0.85 + roll(tree_id, SALT_SIZE) * 0.35,
            ..p
        });
    }
    Some(p)
}

/// [`grows_cactus`] at a world's cactus density (nought: none).
pub fn grows_cactus_in(density: u32, tree_id: u32, word: u32) -> bool {
    if (word >> 24) & 1 == 1 || (word >> crate::flora::BEACH_BACK_BIT) & 1 == 1 {
        return false;
    }
    let material = word & 0xff;
    let biome = (word >> 8) & 0xff;
    biome == 3
        && (material == 1 || material == 4)
        && shader_hash(tree_id ^ SALT_CACTUS) & 0xff < density
}

// ---- the mockup's builders ----

type V3 = [f64; 3];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scl(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn norm(a: V3) -> V3 {
    let l = len(a);
    let l = if l == 0.0 { 1.0 } else { l };
    scl(a, 1.0 / l)
}
fn lerp3(a: V3, b: V3, t: f64) -> V3 {
    add(a, scl(sub(b, a), t))
}
/// `rotAxis`: `v` turned by `ang` about the unit `axis` (three.js's
/// quaternion from an axis and an angle).
fn rot_axis(v: V3, axis: V3, ang: f64) -> V3 {
    let (s, c) = ang.sin_cos();
    let k = norm(axis);
    let kv = cross(k, v);
    let kd = k[0] * v[0] + k[1] * v[1] + k[2] * v[2];
    add(add(scl(v, c), scl(kv, s)), scl(k, kd * (1.0 - c)))
}

/// The mockup's `rngOf`: xorshift32, 0..1.
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 1 } else { seed })
    }
    pub fn float(&mut self) -> f64 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.0 = s;
        f64::from(s) / 4_294_967_296.0
    }
}

/// One vertex of a near tree, in the tree's own frame (y up, metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// The card's id 0..1 (zero on bark): its autumn colour and its turn to
    /// fall in winter.
    pub card: f32,
    /// The mockup's root-to-tip AO, 0..1, times the crown's occlusion on a
    /// conifer (`conifer-shading` B).
    pub ao: f32,
    /// The card's own facing up the tree, its unbent normal's y: branch
    /// snow reads this, not the lit normal a conifer's card is bent to
    /// (`conifer-shading` A).
    pub card_up: f32,
    pub leaf: bool,
    /// A vine's card (design 12.4): drawn in its own green and cut.
    pub vine: bool,
}

/// The mockup's `GB`, one for bark and one for leaves.
#[derive(Default)]
struct Gb {
    v: Vec<TreeVertex>,
    leaf: bool,
    vine: bool,
}
impl Gb {
    fn new(leaf: bool) -> Self {
        Gb {
            v: Vec::new(),
            leaf,
            vine: false,
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn tri(&mut self, p: [V3; 3], uv: [[f64; 2]; 3], n: Option<[V3; 3]>, card: f64, ao: [f64; 3]) {
        let n = n.unwrap_or_else(|| {
            let f = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
            [f, f, f]
        });
        for i in 0..3 {
            self.v.push(TreeVertex {
                position: p[i].map(|x| x as f32),
                normal: n[i].map(|x| x as f32),
                uv: uv[i].map(|x| x as f32),
                card: card as f32,
                ao: ao[i] as f32,
                card_up: n[i][1] as f32,
                leaf: self.leaf,
                vine: self.vine,
            });
        }
    }
    fn quad(&mut self, q: [V3; 4], uv: [[f64; 2]; 4], n: V3, card: f64, ao: [f64; 4]) {
        let n = Some([n, n, n]);
        self.tri(
            [q[0], q[1], q[2]],
            [uv[0], uv[1], uv[2]],
            n,
            card,
            [ao[0], ao[1], ao[2]],
        );
        self.tri(
            [q[0], q[2], q[3]],
            [uv[0], uv[2], uv[3]],
            n,
            card,
            [ao[0], ao[2], ao[3]],
        );
    }
    /// A prism of `sides` from `p0` to `p1`, radius `r0` to `r1`.
    #[allow(clippy::too_many_arguments)]
    fn tube(&mut self, p0: V3, p1: V3, r0: f64, r1: f64, sides: u32, v_scale: f64) {
        let ax = norm(sub(p1, p0));
        let length = len(sub(p1, p0));
        let t1 = norm(if ax[1].abs() < 0.95 {
            cross(ax, [0.0, 1.0, 0.0])
        } else {
            cross(ax, [1.0, 0.0, 0.0])
        });
        let t2 = cross(ax, t1);
        let tau = std::f64::consts::PI * 2.0;
        for i in 0..sides {
            let a0 = f64::from(i) / f64::from(sides) * tau;
            let a1 = f64::from(i + 1) / f64::from(sides) * tau;
            let d0 = add(scl(t1, a0.cos()), scl(t2, a0.sin()));
            let d1 = add(scl(t1, a1.cos()), scl(t2, a1.sin()));
            let a = add(p0, scl(d0, r0));
            let b = add(p0, scl(d1, r0));
            let c = add(p1, scl(d1, r1));
            let d = add(p1, scl(d0, r1));
            let nm = norm(add(d0, d1));
            let (u0, u1, v1) = (
                f64::from(i) / f64::from(sides),
                f64::from(i + 1) / f64::from(sides),
                length / v_scale,
            );
            self.quad(
                [a, b, c, d],
                [[u0, 0.0], [u1, 0.0], [u1, v1], [u0, v1]],
                nm,
                0.0,
                [0.7, 0.7, 1.0, 1.0],
            );
        }
    }
}

/// `leafCard`: a card rooted on its branch at `root`, running out along
/// `dir` to its tip; the root edge half the tip's width.
#[allow(clippy::too_many_arguments)]
fn leaf_card(
    gb: &mut Gb,
    root: V3,
    dir: V3,
    length: f64,
    w: f64,
    rnd: &mut Rng,
    cid: f64,
    face: V3,
    n_out: Option<V3>,
) {
    let dir = norm(dir);
    let mut side = cross(face, dir);
    if len(side) < 1e-3 {
        side = cross([1.0, 0.0, 0.0], dir);
    }
    side = norm(rot_axis(norm(side), dir, (rnd.float() - 0.5) * 0.9));
    let root = add(root, scl(side, (rnd.float() - 0.5) * 0.04));
    let mut n = norm(cross(dir, side));
    if n[1] < 0.0 {
        n = scl(n, -1.0);
    }
    let nn = match n_out {
        Some(o) => norm(add(scl(o, 0.6), scl(n, 0.4))),
        None => n,
    };
    let tip = add(root, scl(dir, length));
    let a = add(root, scl(side, -w * 0.25));
    let b = add(root, scl(side, w * 0.25));
    let c = add(tip, scl(side, w / 2.0));
    let d = add(tip, scl(side, -w / 2.0));
    gb.quad(
        [a, b, c, d],
        [[0.25, 0.0], [0.75, 0.0], [1.0, 1.0], [0.0, 1.0]],
        nn,
        cid,
        [0.7, 0.7, 1.0, 1.0],
    );
}

/// `branchTree`'s parameters (the mockup's `P`).
struct P {
    trunk_h: f64,
    trunk_r: f64,
    crown: u32,
    len: f64,
    depth: u32,
    kids: u32,
    spread: f64,
    up: f64,
    shrink: f64,
    taper: f64,
    leaf_s: f64,
    cards: u32,
    fan: f64,
    droop: f64,
}

struct Twig {
    a: V3,
    b: V3,
    d: V3,
}

/// `branchTree`: recursing branches, every last-order branch carrying leaf
/// cards rooted along it. Returns the twigs and pushes the fruit anchors.
fn branch_tree(
    bark: &mut Gb,
    leaves: &mut Gb,
    rnd: &mut Rng,
    p: &P,
    anchors: &mut Vec<V3>,
) -> Vec<Twig> {
    let mut twigs = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn br(
        bark: &mut Gb,
        rnd: &mut Rng,
        p: &P,
        twigs: &mut Vec<Twig>,
        at: V3,
        dir: V3,
        length: f64,
        r: f64,
        depth: u32,
    ) {
        let end = add(at, scl(dir, length));
        let sides = if depth + 1 >= p.depth { 6 } else { 5 };
        bark.tube(at, end, r, r * p.taper, sides, 1.2);
        if depth <= 1 {
            twigs.push(Twig {
                a: at,
                b: end,
                d: dir,
            });
        }
        if depth == 0 {
            return;
        }
        for k in 0..p.kids {
            let t = if p.kids == 1 {
                1.0
            } else {
                0.55 + 0.45 * f64::from(k + 1) / f64::from(p.kids)
            };
            let start = add(at, scl(dir, length * t));
            let az = rnd.float() * std::f64::consts::PI * 2.0 + f64::from(k) * 2.1;
            let side = norm([az.cos(), 0.0, az.sin()]);
            let mut nd = norm(add(
                scl(dir, p.spread.cos()),
                scl(side, p.spread.sin() * (0.7 + rnd.float() * 0.6)),
            ));
            nd = norm(add(nd, [0.0, p.up, 0.0]));
            let next_len = length * p.shrink * (0.8 + rnd.float() * 0.4);
            br(
                bark,
                rnd,
                p,
                twigs,
                start,
                nd,
                next_len,
                r * p.taper * 0.85,
                depth - 1,
            );
        }
    }
    let top = [0.0, p.trunk_h, 0.0];
    bark.tube([0.0; 3], top, p.trunk_r, p.trunk_r * 0.75, 6, 1.2);
    for k in 0..p.crown {
        let az = f64::from(k) / f64::from(p.crown) * std::f64::consts::PI * 2.0 + rnd.float();
        let d = norm([
            az.cos() * p.spread.sin(),
            p.spread.cos() + p.up,
            az.sin() * p.spread.sin(),
        ]);
        let at = add(top, [0.0, -rnd.float() * p.trunk_h * 0.25, 0.0]);
        br(
            bark,
            rnd,
            p,
            &mut twigs,
            at,
            d,
            p.len,
            p.trunk_r * 0.6,
            p.depth,
        );
    }
    let centre = [0.0, p.trunk_h + p.len * 0.8, 0.0];
    for tw in &twigs {
        let cid = 0.05 + rnd.float() * 0.95;
        for c in 0..p.cards {
            let t = 0.3 + 0.7 * (f64::from(c) + 0.5) / f64::from(p.cards);
            let root = lerp3(tw.a, tw.b, t);
            let side = norm(cross(tw.d, [0.0, 1.0, 0.0]));
            let sign = if c % 2 == 1 { 1.0 } else { -1.0 };
            let fan = add(tw.d, scl(side, sign * p.fan * (0.6 + rnd.float() * 0.6)));
            let dir = norm(add(fan, [0.0, -p.droop + (rnd.float() - 0.5) * 0.3, 0.0]));
            let length = p.leaf_s * (0.8 + rnd.float() * 0.4);
            leaf_card(
                leaves,
                root,
                dir,
                length,
                p.leaf_s * 0.8,
                rnd,
                cid,
                [0.0, 1.0, 0.0],
                Some(norm(sub(root, centre))),
            );
        }
        leaf_card(
            leaves,
            tw.b,
            norm(add(tw.d, [0.0, 0.2, 0.0])),
            p.leaf_s,
            p.leaf_s * 0.8,
            rnd,
            cid,
            [0.0, 1.0, 0.0],
            Some(norm(sub(tw.b, centre))),
        );
    }
    for tw in &twigs {
        anchors.push(tw.b);
        anchors.push(lerp3(tw.a, tw.b, 0.6));
    }
    twigs
}

/// `assets/config/conifer_shading.ron`, built in: the conifer shading the
/// owner approved on M13's Conifers tab (2026-12-02).
pub const CONIFER_SHADING_RON: &str = include_str!("../../../assets/config/conifer_shading.ron");

/// How a conifer's crown is shaded (`openspec/changes/conifer-shading`,
/// design 3 A to D). All fractions, unitless.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct ConiferShading {
    /// A: how far a needle card's lit normal is bent toward the outside of
    /// the crown, 0 (its own facing) to 1 (straight out from the axis).
    pub outward: f32,
    /// B: a card's occlusion at the trunk, rising to 1 at the branch tips.
    pub crown_inner_ao: f32,
    /// B: a card's occlusion at the crown's foot, rising to 1 at its top.
    pub crown_low_ao: f32,
    /// C: how much of the needle tile's own contrast a card keeps against
    /// the tile's mean (the broadleaf's is `flora::LEAF_DETAIL`).
    pub needle_detail: f32,
    /// D: each tree's needles times 1 plus or minus this, from its seed.
    pub tree_value: f32,
    /// D: each tree's hue nudge, yellow-green to blue-green, plus or minus.
    pub tree_hue: f32,
    /// E: a wrap term on needles. Held back (design 4): it must be None.
    pub wrap: Option<f32>,
}

impl ConiferShading {
    /// The shipped file, parsed and validated.
    pub fn shipped() -> Self {
        let c: Self = ron::from_str(CONIFER_SHADING_RON).expect("conifer_shading.ron parses");
        c.validate().expect("conifer_shading.ron is valid");
        c
    }
    pub fn validate(&self) -> Result<(), String> {
        let unit = |name: &str, v: f32| {
            if v.is_finite() && (0.0..=1.0).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name} {v} is outside 0..1"))
            }
        };
        unit("outward", self.outward)?;
        unit("crown_inner_ao", self.crown_inner_ao)?;
        unit("crown_low_ao", self.crown_low_ao)?;
        unit("needle_detail", self.needle_detail)?;
        if !(self.tree_value.is_finite() && (0.0..=0.3).contains(&self.tree_value)) {
            return Err(format!("tree_value {} is outside 0..0.3", self.tree_value));
        }
        if !(self.tree_hue.is_finite() && (0.0..=0.2).contains(&self.tree_hue)) {
            return Err(format!("tree_hue {} is outside 0..0.2", self.tree_hue));
        }
        if self.wrap.is_some() {
            return Err("wrap is held back (conifer-shading design 4): leave it None".into());
        }
        Ok(())
    }
}

/// A conifer's crown axis, as [`build`] grew it.
#[derive(Clone, Copy, Debug)]
enum CrownAxis {
    /// Upright, its whorls from 1.2 m to `h`, a whorl's branch
    /// `(1 - t) * 2.3 + 0.35` long (the builder's own `l_br`).
    Pine { h: f64 },
    /// The krummholz's trunk leaning `lean` to the lee (+x) by the height
    /// `rise`, its stem standing on from there.
    Lee { lean: f64, rise: f64 },
}

/// The mockup's `smoothstep(0, 1, x)`.
fn smooth01(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `conifer-shading` A and B over a conifer's needle cards: each card's
/// lit normal bent out from the crown's axis at its height, and its AO times
/// the crown's, darker toward the trunk and toward the crown's foot. The
/// card's own facing stays in `card_up` for the snow.
fn shade_crown(leaves: &mut [TreeVertex], axis: CrownAxis, c: &ConiferShading) {
    let top = leaves
        .iter()
        .map(|v| f64::from(v.position[1]))
        .fold(0.0f64, f64::max)
        .max(0.1);
    for v in leaves.iter_mut() {
        let [x, y, z] = v.position.map(f64::from);
        let (ax, depth, height) = match axis {
            CrownAxis::Pine { h } => {
                let t = ((y - 1.2) / (h - 1.2)).clamp(0.0, 1.0);
                let reach = (1.0 - t) * 2.3 + 0.35;
                (0.0, x.hypot(z) / reach, t)
            }
            CrownAxis::Lee { lean, rise } => {
                let ax = lean * (y / rise).clamp(0.0, 1.0);
                // The longest lee branch: 0.25 + 1.6 (the builder's reach).
                ((ax), (x - ax).hypot(z) / 1.85, (y / top).clamp(0.0, 1.0))
            }
        };
        let crown = (f64::from(c.crown_inner_ao)
            + (1.0 - f64::from(c.crown_inner_ao)) * smooth01(depth))
            * (f64::from(c.crown_low_ao) + (1.0 - f64::from(c.crown_low_ao)) * height);
        v.ao = (f64::from(v.ao) * crown) as f32;
        let out = norm([x - ax, 0.0, z]);
        if len([x - ax, 0.0, z]) > 1e-6 {
            let n0 = v.normal.map(f64::from);
            let k = f64::from(c.outward);
            let bent = norm(add(scl(n0, 1.0 - k), scl(out, k)));
            v.normal = bent.map(|x| x as f32);
        }
    }
}

/// One built variant: its vertices (bark first, then leaves), its fruit
/// anchors and the frame the bake fits it in.
#[derive(Clone, Debug)]
pub struct TreeModel {
    pub species: Species,
    pub variant: u32,
    pub vertices: Vec<TreeVertex>,
    /// How many of `vertices` are bark (they come first).
    pub bark: usize,
    /// How many are vines (they come last, design 12.4).
    pub vines: usize,
    pub anchors: Vec<[f32; 3]>,
    /// The mockup's `Hh` and `Wd`: the height and the width the impostor
    /// spans, metres.
    pub height: f32,
    pub width: f32,
    /// The bake's frame, from just under the base to the tilted top.
    pub lo: f32,
    pub hi: f32,
}

/// A vine's cards (design 12.4): how wide a card is at its broad end, the
/// longest piece of a strand, and a strand's cards (the least, and how many
/// more it may have), metres.
pub const VINE_WIDTH_M: f64 = 0.5;
pub const VINE_PIECE_M: f64 = 0.8;
pub const VINE_CARDS: (u32, u32) = (4, 4);
/// A vine's own green, over the crown's leaf colour: a little yellower and
/// lighter, in the jungle's palette. The near draw and the bake both use it.
pub const VINE_TINT: [f32; 3] = [1.08, 1.12, 0.62];
/// The cut a vine's card takes in `planet_surface.wgsl`'s `leaf_mask`.
pub const VINE_MASK: u32 = 3;

/// That cut (`leaf_mask`'s `m == 3u`): a stem the card's whole length and
/// three broad leaves on it, side to side, on the tile's 32 x 32 texels. The
/// bake keeps a vine's pixel by it, as the near draw does.
pub fn vine_mask(uv: [f32; 2]) -> bool {
    let q = uv.map(|c| ((c.clamp(0.0, 0.999) * 32.0).floor() + 0.5) / 32.0);
    let (x, y) = (q[0] - 0.5, q[1]);
    if x.abs() < 0.06 {
        return true;
    }
    (0..3u32).any(|k| {
        let s = (k % 2) as f32 * 2.0 - 1.0;
        let d = [(x - s * 0.18) / 0.2, (y - (k as f32 + 0.5) / 3.0) / 0.2];
        d[0] * d[0] + d[1] * d[1] < 1.0
    })
}

/// The shader's `leaf_mask` (`planet_surface.wgsl`): a card's shape cut
/// from its tile by a pixel mask (1 leaves up a twig, 2 a needle spray, 3 a
/// vine, 4 a frond). v = 0 is the root edge. The planted trees' draw cuts
/// its leaf tile with it (`regrow-everything` design 4).
pub fn leaf_mask(uv: [f32; 2], m: u32) -> bool {
    if m == VINE_MASK {
        return vine_mask(uv);
    }
    if m == SOLID_MASK {
        return true;
    }
    let q = uv.map(|c| ((c.clamp(0.0, 0.999) * 32.0).floor() + 0.5) / 32.0);
    let (x, y) = (q[0] - 0.5, q[1]);
    let ax = x.abs();
    match m {
        1 => {
            if ax < 0.04 && y < 0.8 {
                return true;
            }
            (0..5u32).any(|k| {
                let fk = k as f32;
                let s = (k % 2) as f32 * 2.0 - 1.0;
                let (c, a2) = if k == 4 {
                    ([0.0, 0.8], [0.0, 1.0])
                } else {
                    let n = (s * s * 0.64 + 1.0f32).sqrt();
                    (
                        [s * 0.2 * (1.0 - fk * 0.1), 0.2 + fk * 0.14],
                        [s * 0.8 / n, 1.0 / n],
                    )
                };
                let d = [x - c[0], y - c[1]];
                let a = d[0] * a2[0] + d[1] * a2[1];
                let b = -d[0] * a2[1] + d[1] * a2[0];
                let wd = 0.11 * (1.0 - a.abs() / 0.17 * 0.7);
                a.abs() < 0.17 && b.abs() < wd
            })
        }
        2 => {
            if ax < 0.035 && y < 0.95 {
                return true;
            }
            if ax > 0.46 * (1.0 - y * 0.8) || y > 0.95 {
                return false;
            }
            (y * 10.0 - ax * 1.8).rem_euclid(1.0) >= 0.45
        }
        _ => {
            let env = 0.46 * (std::f32::consts::PI * y.clamp(0.0, 1.0)).sin().powf(0.7);
            if ax < 0.035 && y < 0.97 {
                return true;
            }
            if ax > env {
                return false;
            }
            (y * 12.0 - ax * 2.5).rem_euclid(1.0) >= 0.35
        }
    }
}

/// How far above the horizontal the bake looks down (`BAKE_TILT`).
pub const BAKE_TILT: f64 = 0.55;

/// Build variant `v` of a species, seeded as the mockup seeds it
/// (`rngOf(9000 + v * 31 + sp.length * 7)`). The mockup's own literals
/// (its 6.28 and 3.14) are kept, so a variant is the tree it draws.
#[allow(clippy::approx_constant)]
pub fn build(species: Species, v: u32) -> TreeModel {
    if crate::tree_glb::file_of(species).is_some() {
        return crate::tree_glb::model(species, v)
            .unwrap_or_else(|e| panic!("assets/models/flora/{}.glb: {e}", species.name()));
    }
    let mut rnd = Rng::new(9000 + v * 31 + species.name().len() as u32 * 7);
    let rnd = &mut rnd;
    let mut b = Gb::new(false);
    let mut l = Gb::new(true);
    let mut anchors: Vec<V3> = Vec::new();
    let up: V3 = [0.0, 1.0, 0.0];
    // A conifer's crown axis (`conifer-shading` A, B): the trunk's lean (x
    // reached at height y), the height its crown tops out at, and how far its
    // longest branches reach. None for every other species.
    let mut crown: Option<CrownAxis> = None;
    match species {
        Species::Oak => {
            let p = P {
                trunk_h: 2.4,
                trunk_r: 0.24,
                crown: 4,
                len: 1.7,
                depth: 2,
                kids: 3,
                spread: 0.7,
                up: 0.25,
                shrink: 0.72,
                taper: 0.7,
                leaf_s: 1.1,
                cards: 3,
                fan: 0.9,
                droop: 0.15,
            };
            branch_tree(&mut b, &mut l, rnd, &p, &mut anchors);
        }
        Species::Birch => {
            let p = P {
                trunk_h: 4.6,
                trunk_r: 0.13,
                crown: 4,
                len: 1.3,
                depth: 2,
                kids: 2,
                spread: 0.45,
                up: 0.5,
                shrink: 0.75,
                taper: 0.7,
                leaf_s: 0.85,
                cards: 3,
                fan: 0.8,
                droop: 0.35,
            };
            branch_tree(&mut b, &mut l, rnd, &p, &mut anchors);
        }
        Species::Willow => {
            let p = P {
                trunk_h: 2.8,
                trunk_r: 0.3,
                crown: 5,
                len: 1.8,
                depth: 1,
                kids: 3,
                spread: 0.9,
                up: 0.35,
                shrink: 0.75,
                taper: 0.7,
                leaf_s: 0.9,
                cards: 2,
                fan: 0.7,
                droop: 0.3,
            };
            let twigs = branch_tree(&mut b, &mut l, rnd, &p, &mut anchors);
            for tw in &twigs {
                // strands hang from the branch tip: root up on the branch, tip down
                let out = norm([tw.d[0], 0.0, tw.d[2]]);
                let length = 2.4 + rnd.float() * 1.6;
                let cid = 0.1 + rnd.float() * 0.9;
                leaf_card(
                    &mut l,
                    tw.b,
                    norm([out[0] * 0.25, -1.0, out[2] * 0.25]),
                    length,
                    0.9,
                    rnd,
                    cid,
                    out,
                    Some(out),
                );
            }
        }
        Species::Acacia => {
            b.tube([0.0; 3], [0.0, 2.0, 0.0], 0.2, 0.16, 6, 1.0);
            let n = 3 + (rnd.float() * 2.0) as u32;
            for k in 0..n {
                let az = f64::from(k) / f64::from(n) * 6.28 + rnd.float();
                let d = norm([az.cos() * 0.8, 1.0, az.sin() * 0.8]);
                let e = add([0.0, 1.9, 0.0], scl(d, 2.4));
                b.tube([0.0, 1.9, 0.0], e, 0.13, 0.07, 5, 1.0);
                for j in 0..2 {
                    let az2 = az + (f64::from(j) - 0.5) * 0.9;
                    let e2 = add(e, [az2.cos() * 1.2, 0.35, az2.sin() * 1.2]);
                    b.tube(e, e2, 0.07, 0.04, 5, 1.0);
                    anchors.push(lerp3(e, e2, 0.55));
                    anchors.push(lerp3(e, e2, 0.85));
                    let tw = norm(sub(e2, e));
                    let cid = 0.1 + rnd.float() * 0.9;
                    for c in 0..5 {
                        let root = lerp3(e, e2, 0.4 + f64::from(c) * 0.15);
                        let a = (f64::from(c) - 2.0) * 0.5 + (rnd.float() - 0.5) * 0.3;
                        let dir = norm(add(rot_axis(tw, up, a), [0.0, 0.05, 0.0]));
                        leaf_card(&mut l, root, dir, 1.3, 1.0, rnd, cid, up, None);
                    }
                }
            }
        }
        Species::Pine => {
            let h = 8.5 + rnd.float() * 1.5;
            crown = Some(CrownAxis::Pine { h });
            b.tube([0.0; 3], [0.0, h, 0.0], 0.2, 0.03, 6, 1.2);
            let mut y = 1.2;
            while y < h - 0.3 {
                let t = (y - 1.2) / (h - 1.2);
                let l_br = (1.0 - t) * 2.3 + 0.35;
                let n = 6;
                for k in 0..n {
                    let az = f64::from(k) / f64::from(n) * 6.28 + y * 1.7;
                    let d = norm([az.cos(), -0.22, az.sin()]);
                    let base = [0.0, y, 0.0];
                    let e = add(base, scl(d, l_br));
                    b.tube(base, e, 0.045, 0.015, 4, 1.0);
                    let cid = 0.1 + rnd.float() * 0.9;
                    let side = norm(cross(d, up));
                    let n2 = ((l_br / 0.32 + 0.5).floor() as u32).max(2);
                    for c in 0..n2 {
                        let tr = (f64::from(c) + 0.3) / f64::from(n2);
                        let root = add(base, scl(d, l_br * tr));
                        let s2 = if c % 2 == 1 { 1.0 } else { -1.0 };
                        let length = (l_br * (1.0 - tr) + 0.3).min(0.75);
                        let dir = norm(add(add(d, scl(side, s2 * 0.55)), [0.0, -0.3, 0.0]));
                        let face = norm(add(up, scl(side, s2 * 1.1)));
                        leaf_card(&mut l, root, dir, length, 0.55, rnd, cid, face, None);
                    }
                    leaf_card(
                        &mut l,
                        add(base, scl(d, l_br * 0.92)),
                        norm(add(d, [0.0, -0.25, 0.0])),
                        0.4,
                        0.36,
                        rnd,
                        cid,
                        norm(add(up, scl(side, 0.8))),
                        None,
                    );
                    if t > 0.25 && t < 0.8 {
                        anchors.push(add(base, scl(d, l_br * (0.55 + 0.3 * rnd.float()))));
                    }
                }
                y += 0.42 + rnd.float() * 0.15;
            }
            for k in 0..3 {
                let a = f64::from(k) * 2.1;
                leaf_card(
                    &mut l,
                    [0.0, h - 0.7, 0.0],
                    norm([a.cos() * 0.3, 1.0, a.sin() * 0.3]),
                    0.8,
                    0.4,
                    rnd,
                    0.5,
                    [(a + 1.57).cos(), 0.0, (a + 1.57).sin()],
                    None,
                );
            }
        }
        Species::Krummholz => {
            // The pine's builder, stunted and swept (design 12): a tapered
            // trunk leaning to the lee (+x), whorls of branches with needle
            // sprays rooted along them, reaching far to the lee and barely
            // to windward. Variant 0 is a flag tree: a stem standing 2 to
            // 2.7 m out of its mat with branches on its lee side only.
            let flag = v == 0;
            let lee: V3 = [1.0, 0.0, 0.0];
            let mat_h = 0.6 + rnd.float() * 0.3;
            let lean = 0.9 + rnd.float() * 0.4;
            let trunk_top = add(scl(lee, lean), [0.0, mat_h * 0.8, 0.0]);
            crown = Some(CrownAxis::Lee {
                lean,
                rise: mat_h * 0.8,
            });
            b.tube([0.0; 3], trunk_top, 0.16, 0.05, 6, 1.2);
            let branch = |b: &mut Gb,
                          l: &mut Gb,
                          rnd: &mut Rng,
                          base: V3,
                          az: f64,
                          reach: f64,
                          rise: f64| {
                let d = norm([az.cos(), rise, az.sin()]);
                let e = add(base, scl(d, reach));
                b.tube(base, e, 0.04, 0.012, 4, 1.0);
                let cid = 0.1 + rnd.float() * 0.9;
                let side = norm(cross(d, up));
                let n2 = ((reach / 0.3 + 0.5).floor() as u32).max(2);
                for c in 0..n2 {
                    let tr = (f64::from(c) + 0.3) / f64::from(n2);
                    let root = add(base, scl(d, reach * tr));
                    let s2 = if c % 2 == 1 { 1.0 } else { -1.0 };
                    let length = (reach * (1.0 - tr) + 0.3).min(0.6);
                    let dir = norm(add(add(d, scl(side, s2 * 0.6)), [0.0, -0.15, 0.0]));
                    let face = norm(add(up, scl(side, s2 * 1.1)));
                    leaf_card(l, root, dir, length, 0.5, rnd, cid, face, None);
                }
            };
            // The mat: low whorls along the leaning trunk.
            let whorls = 4;
            for w in 0..whorls {
                let t = (f64::from(w) + 0.5) / f64::from(whorls);
                let base = lerp3([0.0, 0.1, 0.0], trunk_top, t);
                anchors.push(add(base, scl(lee, 0.4 + 0.3 * t)));
                for k in 0..6 {
                    let az = f64::from(k) / 6.0 * 6.28 + t * 1.7 + rnd.float() * 0.4;
                    // Lee-ness: 1 straight downwind, 0 straight upwind.
                    let lee_ness = 0.5 + 0.5 * az.cos();
                    let reach = 0.25 + 1.6 * lee_ness * lee_ness * (1.0 - 0.35 * t);
                    let rise = -0.05 + 0.1 * rnd.float();
                    branch(&mut b, &mut l, rnd, base, az, reach, rise);
                }
            }
            if flag {
                let h = 2.0 + rnd.float() * 0.7;
                let stem_top = add(trunk_top, [0.15, h - mat_h * 0.8, 0.0]);
                b.tube(trunk_top, stem_top, 0.06, 0.02, 5, 1.2);
                let mut y = mat_h + 0.3;
                while y < h - 0.15 {
                    let t = (y - mat_h) / (h - mat_h);
                    let base = lerp3(trunk_top, stem_top, t);
                    for k in 0..3 {
                        // The lee side only.
                        let az = (f64::from(k) - 1.0) * 0.55 + rnd.float() * 0.2;
                        let reach = (1.0 - t) * 0.9 + 0.3;
                        branch(&mut b, &mut l, rnd, base, az, reach, -0.1);
                    }
                    y += 0.35 + rnd.float() * 0.1;
                }
            }
        }
        Species::Kapok => {
            let h = 7.0 + rnd.float();
            b.tube([0.0; 3], [0.0, h, 0.0], 0.36, 0.24, 6, 1.4);
            for k in 0..4 {
                let az = f64::from(k) * 1.57 + rnd.float() * 0.4;
                b.tube(
                    [az.cos() * 0.9, 0.0, az.sin() * 0.9],
                    [0.0, 1.8, 0.0],
                    0.12,
                    0.05,
                    4,
                    1.0,
                );
            }
            for k in 0..6 {
                let az = f64::from(k) / 6.0 * 6.28 + rnd.float() * 0.5;
                let ex = az.cos() * (2.4 + rnd.float());
                let ey = h + 0.6 + rnd.float() * 0.6;
                let ez = az.sin() * (2.4 + rnd.float());
                let e = [ex, ey, ez];
                let s = [0.0, h - 0.4, 0.0];
                b.tube(s, e, 0.16, 0.07, 5, 1.0);
                anchors.push(lerp3(s, e, 0.55));
                anchors.push(lerp3(s, e, 0.8));
                let d = norm(sub(e, s));
                let side = norm(cross(d, up));
                let cid = 0.1 + rnd.float() * 0.9;
                for c in 0..6 {
                    let root = lerp3(s, e, 0.45 + f64::from(c) * 0.1);
                    let sign = if c % 2 == 1 { 1.0 } else { -1.0 };
                    let fan = add(d, scl(side, sign * (0.5 + rnd.float() * 0.6)));
                    let dir = norm(add(fan, [0.0, 0.15 - rnd.float() * 0.3, 0.0]));
                    leaf_card(
                        &mut l,
                        root,
                        dir,
                        1.6,
                        1.3,
                        rnd,
                        cid,
                        up,
                        Some(norm(sub(root, [0.0, h, 0.0]))),
                    );
                }
            }
        }
        Species::Palm => {
            let h = 6.0 + rnd.float() * 1.5;
            let lean = (rnd.float() - 0.5) * 1.6;
            let mut prev = [0.0; 3];
            for i in 1..=6 {
                let t = f64::from(i) / 6.0;
                let p = [lean * t * t, h * t, 0.0];
                b.tube(prev, p, 0.19 - t * 0.05, 0.19 - t * 0.06, 6, 0.6);
                prev = p;
            }
            let top = prev;
            for k in 0..6 {
                let a = f64::from(k) * 1.05;
                anchors.push(add(top, [a.cos() * 0.22, -0.05, a.sin() * 0.22]));
            }
            for k in 0..9 {
                let az = f64::from(k) / 9.0 * 6.28 + rnd.float() * 0.3;
                let d = [az.cos(), 0.0, az.sin()];
                let side = [-d[2], 0.0, d[0]];
                let cid = 0.1 + rnd.float() * 0.9;
                for s in 0..4 {
                    let t0 = f64::from(s) / 4.0;
                    let t1 = f64::from(s + 1) / 4.0;
                    let ll = 2.8;
                    let y0 = 0.5 * t0 - 2.0 * t0 * t0;
                    let y1 = 0.5 * t1 - 2.0 * t1 * t1;
                    let w0 = 0.15 + 0.45 * (std::f64::consts::PI * t0.max(0.15)).sin();
                    let w1 = 0.15 + 0.45 * (std::f64::consts::PI * t1).sin();
                    let a = add(top, [d[0] * ll * t0, y0, d[2] * ll * t0]);
                    let c = add(top, [d[0] * ll * t1, y1, d[2] * ll * t1]);
                    let nn = norm([d[0] * 0.3, 1.0, d[2] * 0.3]);
                    l.quad(
                        [
                            sub(a, scl(side, w0)),
                            add(a, scl(side, w0)),
                            add(c, scl(side, w1)),
                            sub(c, scl(side, w1)),
                        ],
                        [[0.0, t0], [1.0, t0], [1.0, t1], [0.0, t1]],
                        nn,
                        cid,
                        [0.8, 0.8, 1.0, 1.0],
                    );
                }
            }
        }
        Species::Cactus => {
            let h = 3.0 + rnd.float() * 1.5;
            b.tube([0.0; 3], [0.0, h, 0.0], 0.26, 0.24, 8, 1.0);
            b.tube([0.0, h, 0.0], [0.0, h + 0.2, 0.0], 0.24, 0.08, 8, 1.0);
            let n = 1 + (rnd.float() * 2.5) as u32;
            for k in 0..n {
                let az = f64::from(k) * 3.14 + rnd.float();
                let d = [az.cos(), 0.0, az.sin()];
                let y = 1.1 + rnd.float() * 1.2;
                let e = add([0.0, y, 0.0], scl(d, 0.7));
                let top = add(e, [0.0, 0.9 + rnd.float() * 0.8, 0.0]);
                b.tube([0.0, y, 0.0], e, 0.15, 0.15, 8, 1.0);
                b.tube(add(e, [0.0, -0.1, 0.0]), top, 0.15, 0.13, 8, 1.0);
                b.tube(top, add(top, [0.0, 0.12, 0.0]), 0.13, 0.05, 8, 1.0);
            }
        }
        // Baked to glTF and read before this match (`tree_glb`).
        _ => unreachable!("{} is baked", species.name()),
    }
    // Vines (`flora-v2` design 12.4): M13 hangs them from the jungle's and
    // the swamp's trees. A strand of narrow leaf cards falls from some of the
    // model's anchors, on a stream of its own so the tree it hangs from is the
    // one it always was. No strand is longer than the lowest anchor is high.
    // Read from the ground (design 12.4's finding): broad crossed cards so a
    // strand is seen from every side, long enough to hang down past the
    // crown into the eye's height, and more of them on the jungle's trees.
    let vine_chance = match species {
        Species::Kapok => 0.6,
        Species::Palm => 0.4,
        Species::Willow => 0.25,
        _ => 0.0,
    };
    if let Some(axis) = crown {
        shade_crown(&mut l.v, axis, &ConiferShading::shipped());
    }
    let leaves = l.v.len();
    l.vine = true;
    if vine_chance > 0.0 && !anchors.is_empty() {
        let mut vr = Rng::new(0x7a1e + v * 131 + species.index() * 17);
        let floor = anchors.iter().map(|a| a[1]).fold(f64::MAX, f64::min);
        let reach = (floor * 0.8).max(0.0);
        for (k, a) in anchors.clone().iter().enumerate() {
            if vr.float() >= vine_chance {
                continue;
            }
            let cards = VINE_CARDS.0 + (vr.float() * f64::from(VINE_CARDS.1)) as u32;
            let piece = (reach / f64::from(cards)).min(VINE_PIECE_M);
            if piece < 0.1 {
                continue;
            }
            let az = vr.float() * 6.28;
            let faces = [[az.cos(), 0.0, az.sin()], [-az.sin(), 0.0, az.cos()]];
            let mut at = *a;
            for c in 0..cards {
                let sway = (vr.float() - 0.5) * 0.12;
                let dir = norm([sway, -1.0, sway * 0.5]);
                let cid = 900.0 + k as f64 + f64::from(c) * 0.01;
                for face in faces {
                    leaf_card(
                        &mut l,
                        at,
                        dir,
                        piece,
                        VINE_WIDTH_M,
                        &mut vr,
                        cid,
                        face,
                        None,
                    );
                }
                at = add(at, scl(dir, piece * 0.95));
            }
        }
    }
    let vines = l.v.len() - leaves;
    let bark = b.v.len();
    let mut vertices = b.v;
    vertices.extend(l.v);
    // The mockup's box: Hh = max y * 1.02, Wd = twice the widest reach * 1.04.
    let (mut top, mut reach) = (0.0f32, 0.0f32);
    for v in &vertices {
        top = top.max(v.position[1]);
        reach = reach.max(v.position[0].abs()).max(v.position[2].abs());
    }
    let height = top * 1.02;
    let width = 2.0 * reach * 1.04;
    let tilt = BAKE_TILT as f32;
    TreeModel {
        species,
        variant: v,
        vertices,
        bark,
        vines,
        anchors: anchors.into_iter().map(|a| a.map(|x| x as f32)).collect(),
        height,
        width,
        lo: -width / 2.0 * tilt.sin(),
        hi: height * tilt.cos() + width / 2.0 * tilt.sin(),
    }
}

// ---- the kit buffer (design 10.2): what `planet_surface.wgsl` reads ----

/// Words per species header, and where the variants' headers start.
pub const SPECIES_WORDS: u32 = 16;
pub const VARIANT_BASE: u32 = SPECIES.len() as u32 * SPECIES_WORDS;
pub const VARIANT_WORDS: u32 = 16;
/// Where the kit's own tiles start, and each one's words (32 x 32 RGBA8).
pub const TILE_BASE: u32 = VARIANT_BASE + SPECIES.len() as u32 * VARIANTS * VARIANT_WORDS;
pub const TILE_WORDS: u32 = 32 * 32;
/// Words per vertex.
pub const VERTEX_WORDS: u32 = 6;

/// A texel source for the bake and the means: an atlas (RGB, 512 x 512,
/// row-major from the top) and the kit's tiles (RGBA, 32 x 32 each).
pub struct Textures {
    pub atlas: Vec<u8>,
    pub atlas_size: u32,
    pub tiles: Vec<Vec<u8>>,
}

impl Textures {
    /// The sRGB texel of `tex` at texel (x, y), y from the tile's top row.
    pub fn texel(&self, tex: Tex, x: u32, y: u32) -> [u8; 3] {
        let (x, y) = (x.min(31), y.min(31));
        match tex {
            Tex::Atlas { sheet, col, row } => {
                let k = self.atlas_size / 512;
                let px = ((sheet % 4) * 128 + col * 32 + x) * k;
                let py = ((sheet / 4) * 128 + row * 32 + y) * k;
                let i = ((py * self.atlas_size + px) * 3) as usize;
                [self.atlas[i], self.atlas[i + 1], self.atlas[i + 2]]
            }
            Tex::Kit(t) => {
                let i = ((y * 32 + x) * 4) as usize;
                let tile = &self.tiles[t as usize];
                [tile[i], tile[i + 1], tile[i + 2]]
            }
        }
    }
    /// The mockup's `atlasTile`: the texel a uv falls in, v counted up from
    /// the tile's bottom (`fract(1 - v)`), nearest.
    pub fn at_uv(&self, tex: Tex, u: f32, v: f32) -> [u8; 3] {
        let x = (u.rem_euclid(1.0) * 32.0).floor() as u32;
        let y = ((1.0 - v).rem_euclid(1.0) * 32.0).floor() as u32;
        self.texel(tex, x, y)
    }
    /// The mean LINEAR colour of a tile (`meanOf`: every texel, 2.2 gamma).
    pub fn mean(&self, tex: Tex) -> [f32; 3] {
        let mut m = [0.0f64; 3];
        for y in 0..32 {
            for x in 0..32 {
                let t = self.texel(tex, x, y);
                for c in 0..3 {
                    m[c] += (f64::from(t[c]) / 255.0).powf(2.2);
                }
            }
        }
        m.map(|c| (c / 1024.0) as f32)
    }
}

/// The savanna's dry olive (`RAMPS.savannaLeaf`): linear luminance 0.07 to
/// 0.23 through three sRGB colours, as linear colour.
pub fn olive(c: [f32; 3]) -> [f32; 3] {
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let t = ((l - 0.07) / (0.23 - 0.07)).clamp(0.0, 1.0);
    let lin = |h: u32| {
        [(h >> 16) & 0xff, (h >> 8) & 0xff, h & 0xff].map(|v| (v as f32 / 255.0).powf(2.2))
    };
    let (a, b, d) = (lin(0x3e3a1a), lin(0x7a7432), lin(0xb7a95a));
    let mix = |x: [f32; 3], y: [f32; 3], k: f32| [0, 1, 2].map(|i| x[i] + (y[i] - x[i]) * k);
    if t < 0.5 {
        mix(a, b, t * 2.0)
    } else {
        mix(b, d, t * 2.0 - 1.0)
    }
}
/// The olive ramp's own colours, added to the snap palette for an olive
/// crown (Sweaft has no dry olive).
pub const OLIVE_COLOURS: [u32; 3] = [0x3e3a1a, 0x7a7432, 0xb7a95a];

/// The whole kit: every variant built, baked, and packed.
pub struct Kit {
    pub models: Vec<TreeModel>,
    pub words: Vec<u32>,
    /// Per species, the near draw's vertex count before the fruit: its
    /// largest variant's.
    pub vertex_max: [u32; SPECIES.len()],
}

fn f(x: f32) -> u32 {
    x.to_bits()
}

/// The near crown's shade the impostors are met to: 0.87 (the mockup's
/// root-to-tip `mix(0.45, 1, ao)`, as it always was), and on a conifer the
/// same measured over its own leaves, whose crown occlusion darkens them.
pub const NEAR_CROWN_SHADE: f32 = 0.87;
pub fn near_crown_shade(models: &[TreeModel], s: Species) -> f32 {
    if !matches!(s, Species::Pine | Species::Krummholz) {
        return NEAR_CROWN_SHADE;
    }
    let (mut sum, mut n) = (0.0f64, 0u32);
    for m in models.iter().filter(|m| m.species == s) {
        for v in &m.vertices[m.bark..m.vertices.len() - m.vines] {
            sum += 0.45 + 0.55 * f64::from(v.ao);
            n += 1;
        }
    }
    if n == 0 {
        NEAR_CROWN_SHADE
    } else {
        (sum / f64::from(n)) as f32
    }
}

/// How many words past an impostor strip's first its relief strip starts
/// (`tree-impostor-depth`): one strip's pixels.
pub const IMPOSTOR_RELIEF: u32 = (crate::tree_bake::STRIP_W * crate::tree_bake::VIEW_H) as u32;

/// Build every species' variants, bake their impostors and pack the kit.
pub fn build_kit(tex: &Textures) -> Kit {
    let mut models = Vec::new();
    for s in SPECIES {
        for v in 0..VARIANTS {
            models.push(build(s, v));
        }
    }
    let mut words = vec![0u32; TILE_BASE as usize];
    // The kit's own tiles.
    for tile in &tex.tiles {
        for p in tile.chunks(4) {
            words.push(
                u32::from(p[0])
                    | u32::from(p[1]) << 8
                    | u32::from(p[2]) << 16
                    | u32::from(p[3]) << 24,
            );
        }
    }
    let mut vertex_max = [0u32; SPECIES.len()];
    for (si, s) in SPECIES.iter().enumerate() {
        let lk = look(*s);
        let h = si * SPECIES_WORDS as usize;
        words[h] = lk.bark.word();
        words[h + 1] = lk.leaf.map_or(u32::MAX, Tex::word);
        words[h + 2] = lk.mask;
        words[h + 3] = u32::from(lk.deciduous)
            | u32::from(lk.olive) << 1
            | u32::from(lk.leaf.is_some()) << 2
            | u32::from(lk.glow) << 3;
        let bm = tex.mean(lk.bark);
        let mut lm = lk.leaf.map_or([0.0; 3], |l| tex.mean(l));
        if lk.olive {
            lm = olive(lm);
        }
        for c in 0..3 {
            words[h + 4 + c] = f(bm[c]);
            words[h + 8 + c] = f(lm[c]);
        }
        // `conifer-shading` C and D: the leaves' detail, and each tree's
        // value and hue shift (nought but on a conifer).
        let conifer = matches!(s, Species::Pine | Species::Krummholz);
        let cs = ConiferShading::shipped();
        words[h + 7] = f(if conifer {
            cs.needle_detail
        } else {
            crate::flora::LEAF_DETAIL
        });
        words[h + 13] = f(if conifer { cs.tree_value } else { 0.0 });
        words[h + 14] = f(if conifer { cs.tree_hue } else { 0.0 });
        // The near crown's mean root-to-tip shade, which the far crowns
        // are met to (word 11); B moves it on a conifer.
        words[h + 11] = f(near_crown_shade(&models, *s));
    }
    for (mi, m) in models.iter().enumerate() {
        let si = m.species.index() as usize;
        vertex_max[si] = vertex_max[si].max(m.vertices.len() as u32);
        let h = (VARIANT_BASE + mi as u32 * VARIANT_WORDS) as usize;
        words[h] = words.len() as u32;
        words[h + 1] = m.vertices.len() as u32;
        for v in &m.vertices {
            words.extend(v.position.map(f));
            let sn = |x: f32| ((x.clamp(-1.0, 1.0) * 127.0).round() as i32 as u8) as u32;
            words.push(
                sn(v.normal[0])
                    | sn(v.normal[1]) << 8
                    | sn(v.normal[2]) << 16
                    | sn(v.card_up) << 24,
            );
            let fx = |x: f32| ((x * 4096.0).round().clamp(0.0, 65535.0)) as u32;
            words.push(fx(v.uv[0]) | fx(v.uv[1]) << 16);
            let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
            words
                .push(b(v.card) | b(v.ao) << 8 | u32::from(v.leaf) << 16 | u32::from(v.vine) << 17);
        }
        words[h + 2] = words.len() as u32;
        words[h + 3] = m.anchors.len() as u32;
        for a in &m.anchors {
            words.extend(a.map(f));
        }
        words[h + 4] = f(m.height);
        words[h + 5] = f(m.width);
        words[h + 6] = f(m.lo);
        words[h + 7] = f(m.hi);
    }
    for (si, max) in vertex_max.iter().enumerate() {
        words[si * SPECIES_WORDS as usize + 12] = *max;
    }
    // The impostors: leafy, and for a deciduous species bare as well.
    for (mi, m) in models.iter().enumerate() {
        let lk = look(m.species);
        let h = (VARIANT_BASE + mi as u32 * VARIANT_WORDS) as usize;
        words[h + 8] = words.len() as u32;
        // Each strip is followed by its relief strip (`tree-impostor-depth`),
        // [`IMPOSTOR_RELIEF`] words on: the shader reads a pixel's normal and
        // AO at the colour's index plus that.
        let (leafy, leafy_relief) = crate::tree_bake::bake_with_relief(m, &lk, tex, false);
        // The baked crown's mean, which the shader meets to the near
        // crown's (words 10..12).
        for (c, v) in crate::tree_bake::crown_mean(&leafy).iter().enumerate() {
            words[h + 10 + c] = f(*v);
        }
        // The far canopy (`intro-cutscene` design 58): the area it covers
        // seen from above and from the side, m² at size one (words 13, 14).
        let (top, side) = crate::tree_bake::crown_fill(&leafy);
        words[h + 13] = f(m.width * m.width * top);
        words[h + 14] = f(m.width * m.height * side);
        words.extend(leafy);
        words.extend(leafy_relief);
        if lk.deciduous {
            words[h + 9] = words.len() as u32;
            let (bare, bare_relief) = crate::tree_bake::bake_with_relief(m, &lk, tex, true);
            words.extend(bare);
            words.extend(bare_relief);
        } else {
            words[h + 9] = words[h + 8];
        }
    }
    Kit {
        models,
        words,
        vertex_max,
    }
}

/// What a biome's forest looks like where its trees are not drawn
/// (`intro-cutscene` design 58, the far canopy): the mean colour of its
/// trees' crowns as the far billboards draw them (each variant's baked
/// crown mean, met to the near leaves' brightness as `tree_albedo_bare`
/// meets it; linear), and the ground a tree covers seen from above and
/// from the side, m², over its species' shares and the trees' sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Canopy {
    pub colour: [f32; 3],
    pub top_m2: f32,
    pub side_m2: f32,
}

/// The mean of a tree's size squared: `size_in`'s 0.85 to 1.2.
pub const SIZE_SQ_MEAN: f32 = 0.85 * 0.85 + 0.85 * 0.35 + 0.35 * 0.35 / 3.0;

/// A biome's [`Canopy`] on a world's roster, from the kit's words, at its
/// table's `density` (trees per 256 cells of `cell_m2`); `None` where it
/// grows no tree. Its colour is what is seen from above: each species'
/// crowns over the share of the ground they cover that no taller species'
/// crowns already hide (a giant redwood's over a glowcap's).
pub fn canopy(
    kit: &Kit,
    roster: &crate::flora_kit::Roster,
    biome: usize,
    density: f32,
    cell_m2: f32,
) -> Option<Canopy> {
    let mix = *roster.trees.get(biome)?;
    let total: f32 = mix.iter().map(|(_, s)| s).sum();
    if mix.is_empty() || total <= 0.0 {
        return None;
    }
    let w = |i: u32| f32::from_bits(kit.words[i as usize]);
    let lum = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let mut out = Canopy::default();
    // Per species: its share, crown colour, top area and height.
    let mut layers = Vec::new();
    for (species, share) in mix {
        let si = species.index();
        let sh = si * SPECIES_WORDS;
        let near = [w(sh + 8), w(sh + 9), w(sh + 10)].map(|c| c * w(sh + 11));
        let k = share / total;
        let mut layer = ([0.0f32; 3], 0.0f32, 0.0f32);
        for v in 0..VARIANTS {
            let mi = (si * VARIANTS + v) as usize;
            let h = VARIANT_BASE + mi as u32 * VARIANT_WORDS;
            let baked = [w(h + 10), w(h + 11), w(h + 12)];
            let met = (lum(near) / lum(baked).max(1e-4)).clamp(0.5, 2.0);
            let kv = 1.0 / VARIANTS as f32;
            for (l, b) in layer.0.iter_mut().zip(baked) {
                *l += kv * b * met;
            }
            layer.1 += kv * w(h + 13) * SIZE_SQ_MEAN;
            layer.2 += kv * kit.models.get(mi).map_or(0.0, |m| m.height);
            out.top_m2 += k * w(h + 13) * SIZE_SQ_MEAN * kv;
            out.side_m2 += k * w(h + 14) * SIZE_SQ_MEAN * kv;
        }
        layers.push((k, layer.0, layer.1, layer.2));
    }
    // Tallest first: what each layer shows past those over it.
    layers.sort_by(|a, b| b.3.total_cmp(&a.3));
    let per_m2 = density.max(0.0) / 256.0 / cell_m2.max(1e-3);
    let (mut open, mut seen, mut colour) = (1.0f32, 0.0f32, [0.0f32; 3]);
    for (k, c, top, _) in &layers {
        let cover = 1.0 - (-per_m2 * k * top).exp();
        let shown = open * cover;
        for i in 0..3 {
            colour[i] += shown * c[i];
        }
        seen += shown;
        open *= 1.0 - cover;
    }
    if seen > 1e-6 {
        out.colour = colour.map(|c| c / seen);
    } else {
        // No density: the share-weighted mean.
        for (k, c, _, _) in &layers {
            for (o, ci) in out.colour.iter_mut().zip(c) {
                *o += k * ci;
            }
        }
    }
    Some(out)
}

/// The crowns' own shading as the far billboards draw them, which a flat
/// ground's light does not have, and the share of the light the shade
/// between them takes (`intro-cutscene` design 58, measured on the
/// approach's stills; `planet_surface.wgsl`'s `CANOPY_SHADE`,
/// `CANOPY_GAP_SHADE`).
pub const CANOPY_SHADE: f32 = 0.55;
pub const CANOPY_GAP_SHADE: f32 = 0.7;

/// A ground's colour under its canopy where the trees are not drawn, in
/// linear light: the gaps in the crowns' shade as often as they cover, and
/// the crowns over `cover` of it (`canopy_ground`'s mix).
pub fn canopy_over(ground: [f32; 3], crown: [f32; 3], cover: f32) -> [f32; 3] {
    std::array::from_fn(|c| {
        let gap = ground[c] * (1.0 - CANOPY_GAP_SHADE * cover);
        gap + (crown[c] * CANOPY_SHADE - gap) * cover
    })
}

/// How much of the ground a forest covers (`intro-cutscene` design 58):
/// `density` trees per 256 cells of `cell_m2`, each covering its canopy's
/// top area and, seen `tan_view` off straight down, its side area times
/// that; trees standing at random, so the gaps fall off as an exponential.
pub fn canopy_cover(density: f32, canopy: &Canopy, cell_m2: f32, tan_view: f32) -> f32 {
    let per_m2 = density.max(0.0) / 256.0 / cell_m2.max(1e-3);
    1.0 - (-per_m2 * (canopy.top_m2 + canopy.side_m2 * tan_view.max(0.0))).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_generator_is_the_mockups_xorshift() {
        // rngOf(1): s = 1 -> 270369 after one step (1 ^ 1<<13 = 8193; ^ >>17 = 8193; ^ <<5 = 270369).
        let mut r = Rng::new(1);
        assert_eq!((r.float() * 4_294_967_296.0) as u64, 270_369);
    }

    #[test]
    fn variants_are_deterministic_and_bounded() {
        // Tenebris's nine; the baked species are held by `tree_glb`'s tests
        // (a giant redwood is past this 15 m bound by design, 23y).
        for s in SPECIES.into_iter().filter(|s| !BAKED_SPECIES.contains(s)) {
            for v in 0..VARIANTS {
                let a = build(s, v);
                let b = build(s, v);
                assert_eq!(a.vertices, b.vertices);
                assert!(a.vertices.len().is_multiple_of(3) && !a.vertices.is_empty());
                assert!(
                    a.vertices.len() < 1 << 16,
                    "{s:?} {v}: the near draw's vertex range"
                );
                // A krummholz mat is under a metre (`mountain-ground` design 12).
                let least = if s == Species::Krummholz { 0.4 } else { 1.0 };
                assert!(a.height > least && a.height < 15.0, "{s:?} {}", a.height);
                assert!(a.width > 0.3 && a.width < 14.0, "{s:?} {}", a.width);
                for p in &a.vertices {
                    assert!(p.position.iter().all(|x| x.is_finite()));
                    assert!(p.uv[0] >= 0.0 && p.uv[1] >= 0.0 && p.uv[0] < 16.0 && p.uv[1] < 16.0);
                }
                // Within 15 m of the base: the cull's tree bound.
                let reach = a
                    .vertices
                    .iter()
                    .map(|p| {
                        (p.position[0].powi(2) + p.position[1].powi(2) + p.position[2].powi(2))
                            .sqrt()
                    })
                    .fold(0.0, f32::max);
                assert!(reach * 1.2 < 15.0, "{s:?} {v} reaches {reach}");
                if s != Species::Cactus && s != Species::Palm {
                    assert!(!a.anchors.is_empty());
                }
            }
        }
    }

    #[test]
    fn every_leaf_card_is_rooted_on_wood() {
        // A card's root edge midpoint (uv v = 0) lies on a branch: within
        // reach of one of the bark's long edges, "on wood, never floating".
        for s in [
            Species::Oak,
            Species::Birch,
            Species::Pine,
            Species::Kapok,
            Species::Acacia,
            Species::Willow,
        ] {
            let m = build(s, 0);
            let edges: Vec<_> = m.vertices[..m.bark]
                .chunks(6)
                .map(|q| (q[0].position, q[2].position))
                .collect();
            let seg = |p: [f32; 3], a: [f32; 3], b: [f32; 3]| {
                let ab = [0, 1, 2].map(|i| b[i] - a[i]);
                let ap = [0, 1, 2].map(|i| p[i] - a[i]);
                let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2])
                    / (ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2]).max(1e-9))
                .clamp(0.0, 1.0);
                (0..3)
                    .map(|i| (ap[i] - ab[i] * t).powi(2))
                    .sum::<f32>()
                    .sqrt()
            };
            // The crown's cards; a vine hangs from the card above it (its own
            // test), so it is left out here.
            for tri in m.vertices[m.bark..m.vertices.len() - m.vines].chunks(6) {
                let root = [0, 1, 2].map(|i| (tri[0].position[i] + tri[1].position[i]) / 2.0);
                let near = edges
                    .iter()
                    .map(|(a, b)| seg(root, *a, *b))
                    .fold(f32::MAX, f32::min);
                assert!(near < 0.6, "{s:?}: a card {near} m from any bark");
            }
        }
    }

    #[test]
    fn the_mix_sums_to_one_and_picks_are_stable() {
        for mix in BIOME_TREES {
            if !mix.is_empty() {
                assert!((mix.iter().map(|(_, w)| w).sum::<f32>() - 1.0).abs() < 1e-6);
            }
        }
        let mut seen = std::collections::HashMap::new();
        for id in 0..20_000u32 {
            let p = pick(id, 2).unwrap();
            assert_eq!(Some(p), pick(id, 2));
            assert!(p.variant < VARIANTS && (0.85..=1.2).contains(&p.size));
            *seen.entry(p.species).or_insert(0) += 1;
        }
        let oak = f64::from(seen[&Species::Oak]) / 20_000.0;
        assert!((oak - 0.6).abs() < 0.02, "{oak}");
        assert!(pick(1, 0).is_none());
        // A mountain's firs (`mountain-ground` design 12), 5 to 8 m.
        for id in 0..2_000u32 {
            let p = pick(id, 6).unwrap();
            assert_eq!(p.species, Species::Pine);
            assert!((0.55..=0.85).contains(&p.size));
        }
    }

    #[test]
    fn a_cactus_is_never_a_tree() {
        for id in 0..10_000u32 {
            for word in [1 | 3 << 8, 4 | 3 << 8] {
                if grows_cactus(id, word) {
                    for table in [crate::flora::TreeTable::V4, crate::flora::TreeTable::V10] {
                        assert!(!crate::flora::grows_tree(&table, id, word));
                    }
                }
            }
            assert!(!grows_cactus(id, 2 | 2 << 8));
        }
        let n = (0..10_000u32)
            .filter(|id| grows_cactus(*id, 4 | 3 << 8))
            .count();
        assert!(n > 150 && n < 500, "{n}");
    }

    /// Vines (design 12.4): the kapok, the palm and the willow carry some;
    /// every strand hangs from one of the model's anchors and falls no lower
    /// than the ground; the other species carry none.
    #[test]
    fn vines_hang_from_anchors_and_never_reach_the_ground() {
        let mut strands = 0;
        for species in SPECIES {
            for v in 0..VARIANTS {
                let m = build(species, v);
                let vines = &m.vertices[m.vertices.len() - m.vines..];
                if !matches!(species, Species::Kapok | Species::Palm | Species::Willow) {
                    assert_eq!(m.vines, 0, "{species:?}");
                    continue;
                }
                assert_eq!(m.vines % 6, 0, "whole cards");
                for card in vines.chunks(6) {
                    assert!(card.iter().all(|p| p.leaf && p.position[1] > 0.0));
                }
                // Each strand's first card starts within a hand of an anchor.
                let mut card = 0;
                while card < vines.len() {
                    let top = vines[card].position;
                    let near = m
                        .anchors
                        .iter()
                        .any(|a| (0..3).map(|i| (a[i] - top[i]).powi(2)).sum::<f32>().sqrt() < 0.2);
                    if near {
                        strands += 1;
                    }
                    card += 6;
                }
            }
        }
        assert!(
            strands >= 8,
            "{strands} strands across the jungle and swamp trees"
        );
    }

    #[test]
    fn report_the_vertex_counts() {
        for s in SPECIES {
            let counts: Vec<_> = (0..VARIANTS).map(|v| build(s, v).vertices.len()).collect();
            println!("{:>7}: {:?}", s.name(), counts);
        }
    }

    /// What a species' vines are, measured off its built models (design
    /// 12.4's finding): the strands a tree carries on average, a card's
    /// width at its broad end, the longest strand, and how high above the
    /// ground the lowest vine leaf hangs.
    fn vine_measure(species: Species) -> (f64, f32, f32, f32) {
        let (mut strands, mut width, mut longest, mut lowest) = (0usize, 0.0f32, 0.0f32, f32::MAX);
        for v in 0..VARIANTS {
            let m = build(species, v);
            let mut top_y = 0.0f32;
            let mut last = [f32::MAX; 3];
            let gap = |a: [f32; 3], b: [f32; 3]| {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
            };
            for card in m.vertices[m.vertices.len() - m.vines..].chunks(6) {
                // The root edge's midpoint, on the anchor.
                let top: [f32; 3] =
                    std::array::from_fn(|i| (card[0].position[i] + card[1].position[i]) / 2.0);
                // A strand starts at an anchor; its crossed twin starts
                // beside the first card, and is the same strand.
                if m.anchors.iter().any(|a| gap(*a, top) < 0.2) && gap(last, top) > 0.15 {
                    last = top;
                    strands += 1;
                    top_y = top[1];
                }
                let (c, d) = (card[2].position, card[5].position);
                width = width.max((0..3).map(|i| (c[i] - d[i]).powi(2)).sum::<f32>().sqrt());
                for p in card {
                    lowest = lowest.min(p.position[1]);
                    longest = longest.max(top_y - p.position[1]);
                }
            }
        }
        (strands as f64 / f64::from(VARIANTS), width, longest, lowest)
    }

    /// Vines read from the ground (design 12.4): a jungle tree carries
    /// several strands, a card is broad enough to be seen at the eye's
    /// distance, and a kapok's strands hang down past its crown toward the
    /// eye. Before: 4.25 strands, 0.16 m cards, the lowest leaf 4.9 m up.
    #[test]
    fn vines_read_from_the_ground() {
        let (strands, width, longest, lowest) = vine_measure(Species::Kapok);
        assert!(strands >= 6.0, "{strands} strands a kapok");
        assert!(width >= 0.45, "cards {width} m wide");
        assert!(longest >= 3.5, "the longest strand {longest} m");
        assert!(lowest <= 3.5, "the lowest vine leaf {lowest} m up");
        let (strands, ..) = vine_measure(Species::Palm);
        assert!(strands >= 2.0, "{strands} strands a palm");
        // Every vine card is marked a vine, and nothing else is.
        for s in SPECIES {
            let m = build(s, 0);
            let n = m.vertices.len();
            assert!(m.vertices[n - m.vines..].iter().all(|v| v.vine && v.leaf));
            assert!(m.vertices[..n - m.vines].iter().all(|v| !v.vine));
        }
    }

    /// The shader's vine is this one: its green, its cut's code, and the
    /// cut's lines (`leaf_mask`'s `m == 3u`, the bake's `vine_mask`).
    #[test]
    fn the_shaders_vine_is_the_kits() {
        let src = include_str!("../../../assets/shaders/planet_surface.wgsl");
        let v = VINE_TINT;
        for line in [
            format!(
                "const VINE_TINT = vec3<f32>({:?}, {:?}, {:?});",
                v[0], v[1], v[2]
            ),
            format!("const VINE_MASK: u32 = {VINE_MASK}u;"),
            "if ax < 0.06 { return true; }".to_string(),
            "let d = vec2(x - s*0.18, y - (f32(k) + 0.5)/3.0)/vec2(0.2, 0.2);".to_string(),
            "tree_split.z = select(max(card_up, 0.0), -1.0, ((word >> 17u) & 1u) == 1u);"
                .to_string(),
        ] {
            assert!(src.contains(&line), "the shader no longer says `{line}`");
        }
        // The cut keeps the stem and about half the card.
        let kept = (0..32)
            .flat_map(|y| (0..32).map(move |x| [(x as f32 + 0.5) / 32.0, (y as f32 + 0.5) / 32.0]))
            .filter(|uv| vine_mask(*uv))
            .count();
        assert!((300..700).contains(&kept), "{kept} of 1024 texels");
        assert!((0..32).all(|y| vine_mask([0.5, (y as f32 + 0.5) / 32.0])));
    }

    #[test]
    fn report_the_vines() {
        for s in [Species::Kapok, Species::Palm, Species::Willow] {
            let (strands, width, longest, lowest) = vine_measure(s);
            println!(
                "{s:?}: {strands:.2} strands a tree, cards {width:.2} m wide, longest {longest:.2} m, lowest leaf {lowest:.2} m up"
            );
        }
    }

    /// `conifer-shading`: the mean outward lean of a species' leaf normals
    /// (horizontal part dotted with the way out from the trunk), over its
    /// four variants, vines left out.
    fn mean_outward(s: Species) -> f64 {
        let (mut sum, mut n) = (0.0, 0.0);
        for v in 0..VARIANTS {
            let m = build(s, v);
            for p in &m.vertices[m.bark..m.vertices.len() - m.vines] {
                let r = f64::from(p.position[0]).hypot(f64::from(p.position[2]));
                if r < 1e-3 {
                    continue;
                }
                sum += (f64::from(p.normal[0]) * f64::from(p.position[0])
                    + f64::from(p.normal[2]) * f64::from(p.position[2]))
                    / r;
                n += 1.0;
            }
        }
        sum / n
    }

    #[test]
    fn the_shipped_conifer_shading_is_the_approved_mockups() {
        let c = ConiferShading::shipped();
        assert_eq!(
            c,
            ConiferShading {
                outward: 0.6,
                crown_inner_ao: 0.5,
                crown_low_ao: 0.65,
                needle_detail: 0.7,
                tree_value: 0.08,
                tree_hue: 0.04,
                wrap: None,
            }
        );
        let bad = ConiferShading {
            wrap: Some(0.3),
            ..c
        };
        assert!(bad.validate().is_err(), "the wrap term is held back");
        let bad = ConiferShading { outward: 1.5, ..c };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn a_pines_needles_face_out_at_least_as_the_oaks_leaves() {
        // Design 1 measured the pine at 0.114 and the oak at 0.450.
        let pine = mean_outward(Species::Pine);
        let oak = mean_outward(Species::Oak);
        assert!(pine >= oak, "pine {pine:.3} against oak {oak:.3}");
        let krummholz = mean_outward(Species::Krummholz);
        assert!(krummholz > 0.3, "krummholz {krummholz:.3}");
    }

    #[test]
    fn a_conifers_snow_reads_the_cards_own_facing() {
        // The bent normal lights the card; the snow reads `card_up`, the
        // unbent normal's y, which still faces up on every needle card.
        for s in [Species::Pine, Species::Krummholz] {
            let m = build(s, 1);
            let leaves = &m.vertices[m.bark..];
            assert!(leaves.iter().all(|p| p.card_up >= 0.0));
            let up = leaves.iter().map(|p| f64::from(p.card_up)).sum::<f64>() / leaves.len() as f64;
            let lit =
                leaves.iter().map(|p| f64::from(p.normal[1])).sum::<f64>() / leaves.len() as f64;
            assert!(
                up > 0.6 && lit < up,
                "{s:?}: card up {up:.3}, lit normal up {lit:.3}"
            );
        }
        // Every other species' card is lit by its own facing.
        let oak = build(Species::Oak, 0);
        for p in &oak.vertices {
            assert!((p.card_up - p.normal[1]).abs() < 1e-6);
        }
    }

    #[test]
    fn a_pines_inner_and_lower_cards_are_darker() {
        let m = build(Species::Pine, 0);
        let leaves = &m.vertices[m.bark..];
        let h = m.height / 1.02;
        let mean = |f: &dyn Fn(&TreeVertex) -> bool| {
            let (s, n) = leaves
                .iter()
                .filter(|p| f(p))
                .fold((0.0f64, 0.0f64), |(s, n), p| (s + f64::from(p.ao), n + 1.0));
            assert!(n > 10.0);
            s / n
        };
        let r = |p: &TreeVertex| p.position[0].hypot(p.position[2]);
        let inner = mean(&|p| r(p) < 0.5);
        let outer = mean(&|p| r(p) > 1.2);
        assert!(inner < outer, "inner {inner:.3}, outer {outer:.3}");
        let low = mean(&|p| p.position[1] < h * 0.35);
        let high = mean(&|p| p.position[1] > h * 0.65);
        assert!(low < high, "low {low:.3}, high {high:.3}");
        // The broadleaf keeps the mockup's root-to-tip 0.7 to 1.
        let oak = build(Species::Oak, 0);
        assert!(
            oak.vertices[oak.bark..]
                .iter()
                .all(|p| p.ao == 0.7 || p.ao == 1.0)
        );
    }

    #[test]
    fn the_near_crown_shade_is_measured_off_the_leaves() {
        // The impostors' brightness match (design 3 B): a broadleaf's near
        // crown keeps the mockup's 0.87, as it was; a conifer's is its own
        // leaves' mean, darker with B.
        let models: Vec<TreeModel> = SPECIES
            .iter()
            .flat_map(|s| (0..VARIANTS).map(move |v| build(*s, v)))
            .collect();
        let measured = |s: Species| {
            let (mut sum, mut n) = (0.0f64, 0.0f64);
            for m in models.iter().filter(|m| m.species == s) {
                for v in &m.vertices[m.bark..m.vertices.len() - m.vines] {
                    sum += 0.45 + 0.55 * f64::from(v.ao);
                    n += 1.0;
                }
            }
            (sum / n) as f32
        };
        for s in [
            Species::Oak,
            Species::Birch,
            Species::Kapok,
            Species::Willow,
        ] {
            assert_eq!(near_crown_shade(&models, s), NEAR_CROWN_SHADE);
        }
        for s in [Species::Pine, Species::Krummholz] {
            let shade = near_crown_shade(&models, s);
            assert!((shade - measured(s)).abs() < 1e-6);
            assert!(shade > 0.5 && shade < NEAR_CROWN_SHADE, "{s:?} {shade}");
            eprintln!("{s:?}: near crown shade {shade:.4}");
        }
    }
}
