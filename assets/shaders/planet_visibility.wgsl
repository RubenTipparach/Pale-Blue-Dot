// Derived GPU visibility only. CPU terrain heights remain authoritative.
struct Cell {
    direction_height: vec4<f32>,
    corners: array<vec4<f32>,6>,
    metadata: vec4<u32>,
    owner_a: vec4<f32>,
    owner_b: vec4<f32>,
    floors: vec4<f32>,
    spare: vec4<u32>,  // x the tree it stands (`distance-lod-fade`)
}
struct Params {
    clip_from_body: mat4x4<f32>, camera: vec4<f32>, sun: vec4<f32>, settings: vec4<f32>,
    water_absorption: vec4<f32>, water_deep: vec4<f32>, weather: vec4<f32>,
    rain: array<vec4<f32>,6>, // wet knobs; overcast sun, fill, fog per cover, fog in rain; sky blue cut, sky dim
    lod_offsets: vec4<u32>, // x base count, y fine-region capacity, z the current set's half (`two-set-dissolve`)
    lod_counts: vec4<u32>,  // live records per fine level of the current set, coarsest first
    lod: vec4<f32>,         // xyz player direction, w base level
    bands: vec4<f32>,       // cos(band radius / R) per fine level, coarsest first
    clutter: vec4<f32>,        // reach m, fade m, blades, base shade
    clutter_chance: vec4<f32>, // grass, flower, rock, bush
    clutter_size: vec4<f32>,   // blade height, blade half-width, rock, bush
    clutter_more: vec4<f32>,   // flower height, shrub chance, shrub size, spare
    column: vec4<f32>,         // tier reach m, cave dark floor, cave dark depth m, cos(2 x reach / R)
    ground: vec4<f32>,         // sod depth m, soil depth m, snow tileset slot, spare
    tilesets: array<vec4<u32>,2>, // atlas slot per biome, in Biome order
    fade: vec4<f32>,           // `detail-fade`: tree fade m, cross-fade progress 0..1, one while it runs; w one for a sun cascade (`sun-shadows`)
    lod_prev: vec4<f32>,       // the partition the cross-fade leaves: xyz its anchor
    bands_prev: vec4<f32>,     // and its band cosines
    lod_counts_prev: vec4<u32>, // and of the set a landing dissolves from, in the other half; zero outside one
    lod_spare: vec4<f32>,
    anchor: vec4<f32>,         // `distance-lod-fade`: the fine set's anchor (`lod` is the fade centre),
    bands_in: vec4<f32>,       // the bands' cross-fade rings' inner edges, cosines,
    bands_prev_in: vec4<f32>,  // and those of the partition a landing dissolves from
    light: vec4<f32>,
    sky_sh: array<vec4<f32>,18>,
    wet: vec4<f32>,
    lamps: array<vec4<f32>,8>,
    reflect: vec4<f32>,
    lamp_bake: vec4<f32>,
    ssr_clip: mat4x4<f32>,
    ssr_eye: vec4<f32>,
    rain_near: vec4<f32>,
    light_ease: vec4<f32>,
    flora: vec4<f32>,          // `flora-v2`: x tufts per cell (zero: blades), y tuft width m, z tuft height m, w the year 0..1
    flora_more: vec4<f32>,     // x mushroom chance, y fern chance, zw spare
    flora_biome: array<vec4<f32>,8>, // per biome: fern weight, mushroom weight, flower bits, deciduous
    tuft_ramps: array<vec4<u32>,8>,  // per biome: the tuft's three tones 0xRRGGBB, w red caps
    plant_means: array<vec4<u32>,8>, // `flora-v2` 9.2, 9.6: per biome the leaves, bark, stone tiles' means 0xRRGGBB, w fruit bits (low 16), tree table (high 16)
    // `intro-cutscene` 23y: the world's tree mix per biome (x the species
    // count and the species, 4 bits each over the count's 4; yzw the first
    // three cumulative shares, f32 bits), and x its cactus density, y its
    // krummholz species (0xff none), z the tallest tree's reach (f32 bits),
    // w the meadows' strength (f32 bits, `intro-cutscene` design 54).
    tree_mix: array<vec4<u32>,8>,
    flora_world: vec4<u32>,
    flora_fall: vec4<f32>,     // 9.4, 9.6: x leaf fall, y gathered under trees, z leaf size, w fruit chance
    tree_fade: array<vec4<f32>,2>, // `flora-v2` 13.3: the point the trees' cross-fade runs from (w its progress 0..1), the point it runs to
    night: vec4<f32>,                   // `night-lights-from-space`, unread here
    night_lights: array<vec4<f32>,128>,
    felled: array<vec4<u32>,16>,  // `flora-v2` 12.5: felled tree ids near the camera, four a lane, zero empty
    picked: array<vec4<u32>,8>,   // and the trees picked bare
    clutter_taken: array<vec4<u32>,16>, // `gather-by-hand`: cells with a piece taken, two a lane (id, a sink byte a piece), zero empty
    shake: vec4<u32>,          // `tree-punch-shake`, unread here
    carried: array<vec4<f32>,8>, // `glowing-mushrooms`, unread here
    sun_tint: vec4<f32>,       // `intro-cutscene` 23y: the world's star's tint on its light (ones on Tenebris)
    moons: array<vec4<f32>,4>, // `moonlight`: the first moon's way (w one while the cascades are its), its light (w its spread), the second's
    // `intro-cutscene` design 58, the far canopy: per biome the crowns'
    // colour (linear) and the cells a tree covers from above; the cells it
    // covers from the side, four biomes a lane; and the trees' reach's
    // timed fade (x how far 0..1, y one coming in, z one to draw the canopy).
    canopy: array<vec4<f32>,8>,
    canopy_more: array<vec4<f32>,3>,
}
fn base_level() -> u32 { return u32(params.lod.w); }
fn finest_level() -> u32 { return base_level() + 4u; }
// A partition of the ground into detail levels: the anchor the bands are
// measured from and the cosine of each fine level's band. The current one is
// `lod`/`bands`; while a landing cross-fades (`detail-fade`) the one it
// replaced is `lod_prev`/`bands_prev`, and an instance drawn for it carries
// PART_OLD in the top bits of its list entry.
struct Partition { anchor: vec3<f32>, bands: vec4<f32>, bands_in: vec4<f32> }
const PART_BOTH: u32 = 0u;
const PART_NEW: u32 = 1u;
const PART_OLD: u32 = 2u;
const PART_SHIFT: u32 = 30u;
const PART_MASK: u32 = 0x3fffffffu;
fn partition_of(mark: u32) -> Partition {
    if mark == PART_OLD { return Partition(params.lod_prev.xyz, params.bands_prev, params.bands_prev_in); }
    return Partition(params.lod.xyz, params.bands, params.bands_in);
}
// How far a direction is into fine level `level`'s band, 0..1, across its
// cross-fade ring (`distance-lod-fade`), as the surface pass measures it.
fn band_t(direction: vec3<f32>, level: u32, part: Partition) -> f32 {
    if level <= base_level() { return 1.0; }
    if level > finest_level() { return 0.0; }
    let out_cos = band_cos_in(part.bands, level);
    if out_cos > 1.0 { return 0.0; }
    let in_cos = band_cos_in(part.bands_in, level);
    let d = dot(direction, part.anchor);
    let span = in_cos - out_cos;
    if span <= 1e-9 { return select(0.0, 1.0, d > out_cos); }
    return clamp((d - out_cos)/span, 0.0, 1.0);
}
fn band_cos_in(bands: vec4<f32>, level: u32) -> f32 {
    let k = level - base_level() - 1u;
    if k == 0u { return bands.x; }
    if k == 1u { return bands.y; }
    if k == 2u { return bands.z; }
    return bands.w;
}
fn band_cos(level: u32) -> f32 { return band_cos_in(params.bands, level); }
// Whether the level below's cell a tile belongs to is drawn at this tile's
// level: the partition rule, one dot product against the partition's anchor.
fn owner_fine_in(owner: vec3<f32>, level: u32, part: Partition) -> bool {
    return dot(owner, part.anchor) > band_cos_in(part.bands, level);
}
fn owner_fine(owner: vec3<f32>, level: u32) -> bool {
    return owner_fine_in(owner, level, partition_of(PART_NEW));
}
// Whether a tile at this level is covered by the next finer band.
fn covered_by_finer_in(direction: vec3<f32>, level: u32, part: Partition) -> bool {
    return level < finest_level() && dot(direction, part.anchor) > band_cos_in(part.bands, level + 1u);
}
fn covered_by_finer(direction: vec3<f32>, level: u32) -> bool {
    return covered_by_finer_in(direction, level, partition_of(PART_NEW));
}
fn floor_of(cell: Cell, side: u32) -> f32 {
    if side == 0u { return cell.owner_a.w; }
    if side == 1u { return cell.owner_b.w; }
    return cell.floors[side - 2u];
}
struct DrawArgs {
    vertex_count: u32,
    instance_count: atomic<u32>,
    first_vertex: u32,
    first_instance: u32,
}
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage,read> cells: array<Cell>;
@group(0) @binding(2) var<storage,read_write> visible: array<u32>;
@group(0) @binding(3) var<storage,read_write> args: array<DrawArgs,21>;
@group(0) @binding(4) var<storage,read_write> foliage: array<u32>;
@group(0) @binding(5) var<storage,read_write> water: array<u32>;
@group(0) @binding(6) var<storage,read_write> clutter: array<u32>;
@group(0) @binding(7) var<storage,read_write> column: array<u32>;
// `flora-v2` design 10.5: the near detailed trees, a region of NEAR_CAP
// entries per species, drawn by `args[5 + species]`, whose vertex counts and
// first vertices the CPU wrote when the buffer was made.
@group(0) @binding(8) var<storage,read_write> near: array<u32>;
const NEAR_CAP: u32 = 4096u;
// Species with a region of the near list (`planet::NEAR_SPECIES`).
const NEAR_SPECIES: u32 = 15u;
// `intro-cutscene` design 41: the far forest's billboards, drawn by
// `args[20]`, one entry a tree (`FAR_CHILD_SHIFT`).
@group(0) @binding(9) var<storage,read_write> far: array<u32>;

// The bottom of a column's span, metres against sea level. `column::BASE_M` in
// pbd-core is the one source; planet_surface.wgsl carries the same constant and
// a test holds all three together.
const COLUMN_BASE_M: f32 = -145.0;

@compute @workgroup_size(1)
fn clear_indirect() {
    // Cap, walls and the cut wall; the tree draw starts after them.
    args[0].vertex_count = 60u;
    atomicStore(&args[0].instance_count, 0u);
    args[0].first_vertex = 0u;
    args[0].first_instance = 0u;
    // A tree's four crossed cards and crown cap (`crossed-tree-cards`); the
    // near model is the near draws'.
    args[1].vertex_count = 30u;
    atomicStore(&args[1].instance_count, 0u);
    args[1].first_vertex = 60u;
    args[1].first_instance = 0u;
    // The water cap: one hexagon fan per listed water cell.
    args[2].vertex_count = 18u;
    atomicStore(&args[2].instance_count, 0u);
    args[2].first_vertex = 0u;
    args[2].first_instance = 0u;
    // Ground clutter: eighteen blades of two segments, then a flower, a
    // pebble, a bush, a dead shrub, a mushroom and a fern (`flora-v2`).
    // CLUTTER_VERTICES in planet.rs is the same arithmetic and a test holds
    // the two together.
    args[3].vertex_count = 564u;
    atomicStore(&args[3].instance_count, 0u);
    args[3].first_vertex = 90u;
    args[3].first_instance = 0u;
    // The inside of the world: a ceiling and a floor per run, then a flank per
    // side per run per stretch of the neighbour's air, then a lamp.
    // COLUMN_VERTICES and COLUMN_FIRST_VERTEX in planet.rs are the same
    // arithmetic and a test holds them together.
    args[4].vertex_count = 936u;
    atomicStore(&args[4].instance_count, 0u);
    args[4].first_vertex = 654u;
    args[4].first_instance = 0u;
    // The near trees: only their instances are counted here.
    for (var s = 5u; s < 20u; s++) {
        atomicStore(&args[s].instance_count, 0u);
    }
    // The far forest's billboards (`intro-cutscene` design 41).
    args[20].vertex_count = FAR_TREE_VERTICES;
    atomicStore(&args[20].instance_count, 0u);
    args[20].first_vertex = FAR_TREE_FIRST_VERTEX;
    args[20].first_instance = 0u;
}

// `flora-v2` design 12.13: a beach's back (version 12, the dry ground just
// behind a warm beach) stands the beach's trees on its own ground: bit 16 of
// the material word, `pbd_core::flora::BEACH_BACK_BIT`. The biome a cell's
// trees are of (`pbd_core::flora::tree_biome`): the beach's there, else the
// biome byte. Only the trees read it.
const BEACH_BACK_BIT: u32 = 16u;
fn tree_biome(word: u32) -> u32 {
    if ((word >> BEACH_BACK_BIT) & 1u) == 1u { return 1u; }
    return (word >> 8u) & 0xffu;
}

// `flora-v2` design 12.5: whether a tree a player felled, or picked bare, is
// in the uniform's short lists (`trees_taken::TreesTaken`, nearest first).
fn tree_felled(id: u32) -> bool {
    if id == 0u { return false; }
    for (var i = 0u; i < 16u; i++) {
        if any(params.felled[i] == vec4<u32>(id)) { return true; }
    }
    return false;
}
fn tree_picked(id: u32) -> bool {
    if id == 0u { return false; }
    for (var i = 0u; i < 8u; i++) {
        if any(params.picked[i] == vec4<u32>(id)) { return true; }
    }
    return false;
}

fn hash(x: u32) -> u32 {
    var h = x*747796405u+2891336453u;
    h = ((h >> ((h >> 28u)+4u))^h)*277803737u;
    return (h>>22u)^h;
}

// One decision about one cell, as a fraction. This is Tenebris's `hash2(tile,
// salt)` in shape rather than bit for bit: its salts index a tile of a 300 m
// world and ours index a cell record, so an identical stream would place
// nothing in the same spot anyway. What carries over is that every decision is
// a pure function of the cell, so a clutter pattern is the same on every frame
// and every run and needs nothing stored. The vertex shader repeats these
// rolls, which is the same arrangement `tile_has_rock` has with the reference's
// own mesher.
fn roll(id: u32, salt: u32) -> f32 {
    return f32(hash(id ^ (salt*2654435761u)) & 0xffffffu)/16777216.;
}

// Salts, one distinct stream per decision. Matching the reference's numbering
// so the two tables can be read side by side.
const SALT_GRASS: u32 = 0x51u;
const SALT_FLOWER: u32 = 0x52u;
const SALT_BUSH: u32 = 0x53u;
const SALT_ROCK: u32 = 0x54u;
const SALT_SHRUB: u32 = 0x55u;
const SALT_MUSH: u32 = 0x56u;
const SALT_FERN: u32 = 0x57u;

fn grassy(material: u32) -> bool { return material==2u || material==3u || material==7u; }
// Dirt and beach sand share index 1, so "bare" is every dry top a pebble can
// sit on. A bush wants soil, so it asks for grass instead of this.
fn bare(material: u32) -> bool { return material==1u || material==4u || material==5u || material==6u; }

// This is the sole clutter eligibility decision, on the same terms as the
// foliage one above: the draw submits an instance only for a cell that grows
// at least one piece, and the vertex path never rejects a whole instance.
// Tenebris gates each kind on the surface BLOCK, which is this project's
// material index, and its own densities are the ones in scatter.ron.
fn has_clutter(cell: Cell, center: vec3<f32>) -> bool {
    let reach = params.clutter.x;
    if reach <= 0. { return false; }
    // The finest tier only. A coarse cell covers four or sixteen of the finest,
    // and spreading one cell's blades over that area would read as a thinning
    // sward rather than a distant one; the band it would appear in is past the
    // range a blade is a pixel wide at anyway.
    let level = cell.metadata.x >> 8u;
    if level != finest_level() { return false; }
    // Nothing grows where water stands (`flora-v2` 12.11).
    if ((cell.metadata.y >> 25u) & 1u) == 1u { return false; }
    if !(owner_fine(cell.owner_a.xyz, level) && owner_fine(cell.owner_b.xyz, level)) { return false; }
    if distance(params.camera.xyz,center) >= reach { return false; }
    let id = cell.metadata.w;
    let material = cell.metadata.y & 0xffu;
    let green = grassy(material);
    let dry = bare(material);
    let grass = green && roll(id,SALT_GRASS) < params.clutter_chance.x;
    let flower = green && roll(id,SALT_FLOWER) < params.clutter_chance.y;
    let bush = green && roll(id,SALT_BUSH) < params.clutter_chance.w;
    // A pebble sits on bare ground, and sparsely on grass, which is the
    // reference's own third.
    let rock_chance = select(params.clutter_chance.z*0.3, params.clutter_chance.z, dry);
    let rock = (green||dry) && roll(id,SALT_ROCK) < rock_chance;
    // Dead twigs are the desert's and the tundra's only ground cover.
    let shrub = (material==4u||material==6u) && roll(id,SALT_SHRUB) < params.clutter_more.y;
    // Mushrooms and ferns at their biome's weight (`flora-v2` design 3), on
    // the rolls the surface pass draws them with.
    let biome = min((cell.metadata.y >> 8u) & 0xffu, 7u);
    let mush = green && roll(id,SALT_MUSH) < min(params.flora_more.x*params.flora_biome[biome].y, 1.);
    let fern = green && roll(id,SALT_FERN) < min(params.flora_more.y*params.flora_biome[biome].x, 1.);
    return grass || flower || bush || rock || shrub || mush || fern;
}

// This is the sole foliage eligibility decision. The foliage indirect draw
// submits geometry only for these cells; its vertex path never rejects trees.
// Trees stand on the three finest levels, never on a midpoint cell that is
// split between a fine and a coarse owner, since its centre is the cut, and
// a coarser cell carries the chance of the finest cells it covers so the
// cover per area is the same at every distance they are drawn at.
fn has_nearby_foliage(cell: Cell, center: vec3<f32>, part: Partition) -> bool {
    let level = cell.metadata.x >> 8u;
    // Trees stand on every fine level, the coarsest fading them out across
    // its ring (`distance-lod-fade`).
    if level + 3u < finest_level() || level > finest_level() { return false; }
    if !(owner_fine_in(cell.owner_a.xyz, level, part) && owner_fine_in(cell.owner_b.xyz, level, part)) { return false; }
    // The Tenebris scatter rule at its own rates. Eligibility is the top
    // block, as it is there: a grass of any kind, or the one tree that grows
    // on a non-grass top, the tundra pine standing in snow. Density is per
    // BIOME out of 256 - jungles pack a closed canopy, swamps grow scattered
    // groves, fields keep the classic 5%, tundra scatters lone pines, and
    // desert and mountain rock grow nothing. A coarse cell stands the tree
    // of the finest cell at its centre (`distance-lod-fade`): the same roll
    // on the same id, so the tree a coarse level keeps is the fine tree that
    // stood there, never one of its own at another place. A quarter of the
    // trees per level out, each at its own size (`intro-cutscene` design 41).
    // A town's footprint grows nothing (`cities-in-the-world` decision 3):
    // bit 24 of the material word, `planet_terrain::CLEARED_BIT`.
    // Nor a cell water stands on (`flora-v2` 12.11): bit 25,
    // `pbd_core::flora::FLOODED_BIT`.
    if ((cell.metadata.y >> 24u) & 3u) != 0u { return false; }
    let roll = hash(cell.spare.x) & 0xffu;
    let material = cell.metadata.y & 0xffu;
    let back = ((cell.metadata.y >> BEACH_BACK_BIT) & 1u) == 1u;
    let biome = tree_biome(cell.metadata.y);
    // `flora-v2` design 12.1: the world's tree table, from the uniform: the
    // high half of `plant_means[biome].w` (`pbd_core::flora::TreeTable::packed`),
    // so an old world keeps its trees and version 10 grows M13's forests.
    let entry = params.plant_means[min(biome, 7u)].w;
    let density = tree_line_density((entry >> 16u) & 0xffu, cell.metadata.y);
    let grass = material==2u || material==3u || material==7u;
    let sand = ((entry >> 24u) & 1u) == 1u && (material==1u || (back && material==4u));
    let pine = ((entry >> 25u) & 1u) == 1u && material==6u;
    let tree = (grass||sand||pine) && roll < density;
    // A tree felled for its wood is gone (design 12.5).
    let standing = tree && !tree_felled(cell.spare.x);
    // `flora-v2` design 10.1: a desert cactus, scenery the tree draw draws
    // but not a tree (`pbd_core::tree_kit::grows_cactus`): it cannot be
    // chopped, so it is no part of the rule above.
    let cactus = biome==3u && (material==1u || material==4u)
        && (hash(cell.spare.x ^ SALT_CACTUS) & 0xffu) < params.flora_world.x;
    return (standing || cactus) && distance(params.camera.xyz,center)<params.settings.w;
}

// `flora-v2` design 10.1: which species a tree is, by its biome's mix
// (`pbd_core::tree_kit::BIOME_TREES`, `pick`), as an index of the near
// draws: oak, birch, kapok, palm, acacia, pine, willow, cactus. The surface
// pass's copy is the same lines.
const SALT_SPECIES: u32 = 0x59u;
const SALT_CACTUS: u32 = 0x5du;
fn tree_species(id: u32, word: u32) -> u32 {
    // `mountain-ground` design 12: krummholz at a version 15 tree line
    // (`pbd_core::flora::KRUMMHOLZ_BIT`), the world's krummholz species
    // where it has one (`intro-cutscene` 23y).
    if krummholz_word(word) && params.flora_world.y != 0xffu {
        return params.flora_world.y;
    }
    // The world's mix (`pbd_core::flora_kit::Roster::packed_mix`): the first
    // species whose cumulative share the roll is under, else the last.
    let mix = params.tree_mix[min(tree_biome(word), 7u)];
    let count = mix.x & 0xfu;
    if count == 0u { return 0u; }
    let r = roll(id, SALT_SPECIES);
    let shares = vec3(bitcast<f32>(mix.y), bitcast<f32>(mix.z), bitcast<f32>(mix.w));
    for (var k = 0u; k < count - 1u; k++) {
        if k < 3u && r < shares[k] { return (mix.x >> (4u + 4u*k)) & 0xfu; }
    }
    return (mix.x >> (4u + 4u*(count - 1u))) & 0xfu;
}
// `mountain-ground` design 12: the record's tree-line thinning and the
// krummholz bit (`pbd_core::flora::TREE_LINE_SHIFT`, `KRUMMHOLZ_BIT`),
// nought on every world before version 15.
const TREE_LINE_SHIFT: u32 = 17u;
const KRUMMHOLZ_BIT: u32 = 21u;
// Off the mountains the same four bits are a forest edge's band
// (`intro-cutscene` design 58, `pbd_core::flora::word_density`): nought the
// table's density, else one of `EDGE_LEVELS`; the krummholz bit is read on
// a Mountains cell only (`pbd_core::flora::krummholz`).
const EDGE_LEVELS = array<u32,16>(0u, 0u, 2u, 5u, 9u, 14u, 20u, 27u, 35u, 45u, 57u, 72u, 90u, 112u, 140u, 175u);
fn tree_line_density(density: u32, word: u32) -> u32 {
    let field = min((word >> TREE_LINE_SHIFT) & 0xfu, 15u);
    if ((word >> 8u) & 0xffu) == 6u { return density*(15u - field)/15u; }
    if field == 0u { return density; }
    return EDGE_LEVELS[field];
}
fn krummholz_word(word: u32) -> bool {
    return ((word >> 8u) & 0xffu) == 6u && ((word >> KRUMMHOLZ_BIT) & 1u) == 1u;
}

// `intro-cutscene` design 41: whether the finest cell `id` on a coarse
// record whose material word is `word` stands a tree: `has_nearby_foliage`'s
// roll, the same lines on the record's word, felled trees and cacti as
// there (`shader_tests::the_far_roll_is_the_foliage_roll`).
fn far_tree_rolls(id: u32, word: u32) -> bool {
    let roll = hash(id) & 0xffu;
    let material = word & 0xffu;
    let back = ((word >> BEACH_BACK_BIT) & 1u) == 1u;
    let biome = tree_biome(word);
    let entry = params.plant_means[min(biome, 7u)].w;
    let density = tree_line_density((entry >> 16u) & 0xffu, word);
    let grass = material==2u || material==3u || material==7u;
    let sand = ((entry >> 24u) & 1u) == 1u && (material==1u || (back && material==4u));
    let pine = ((entry >> 25u) & 1u) == 1u && material==6u;
    let tree = (grass||sand||pine) && roll < density;
    let standing = tree && !tree_felled(id);
    let cactus = biome==3u && (material==1u || material==4u)
        && (hash(id ^ SALT_CACTUS) & 0xffu) < params.flora_world.x;
    return standing || cactus;
}
// Whether a coarse record stands the far forest's billboards for partition
// `part`: one of the three coarser fine levels, drawn there as its trees
// are (`has_nearby_foliage`), not cleared or flooded, within the trees'
// range of the eye by its own width.
fn far_ground(cell: Cell, center: vec3<f32>, part: Partition, reach: f32) -> bool {
    let level = cell.metadata.x >> 8u;
    if level + 3u < finest_level() || level >= finest_level() { return false; }
    if !(owner_fine_in(cell.owner_a.xyz, level, part) && owner_fine_in(cell.owner_b.xyz, level, part)) { return false; }
    if ((cell.metadata.y >> 24u) & 3u) != 0u { return false; }
    return distance(params.camera.xyz, center) < params.settings.w + reach;
}

// Whether this cell has a voxel column to draw the inside of. The CPU decides
// membership when it builds the tier and stamps the slot into the record, so
// this is a read rather than a second copy of the radius rule. A reach of zero
// is the config's off switch and turns the whole pass off here.
fn has_column(cell: Cell, center: vec3<f32>) -> bool {
    if params.column.x <= 0. { return false; }
    if (cell.metadata.x >> 8u) != finest_level() { return false; }
    // The slot plus one, in the high half of the skylight word. An integer
    // field rather than a spare f32: a slot written as float bits is a denormal
    // and a driver may flush it to zero, which would read as no column at all.
    if (cell.metadata.z >> 16u) == 0u { return false; }
    // ANGULAR reach, not a straight-line distance to the cell's cap.
    //
    // The first cut measured `distance(camera, center)` against twice the
    // tier's reach, and `center` is the cell's SURFACE point. A camera deep
    // underground is far from every surface point around it, so at 217 m down
    // the gate dropped every column in the tier and the capture came back with
    // no cave in it at all - the world seen from below, exactly as it looks
    // with the tier switched off. How far down the camera is has nothing to do
    // with whether a column near it is worth drawing.
    let camera_dir = params.camera.xyz*inverseSqrt(max(dot(params.camera.xyz,params.camera.xyz),1.));
    return dot(cell.direction_height.xyz,camera_dir) > params.column.w;
}

// What a record slot holds (`two-set-dissolve`): the base; the current fine
// set (NOW); the set the running landing dissolves from (BEFORE), in the other
// half of the fine regions; or nothing live (DEAD), the rest of a region being
// stale from an earlier set. The old half's counts are zero outside a
// dissolve, so it is all DEAD then.
const SLOT_DEAD: u32 = 0u;
const SLOT_BASE: u32 = 1u;
const SLOT_NOW: u32 = 2u;
const SLOT_BEFORE: u32 = 3u;
fn count_of(counts: vec4<u32>, k: u32) -> u32 {
    if k == 0u { return counts.x; }
    if k == 1u { return counts.y; }
    if k == 2u { return counts.z; }
    return counts.w;
}
fn slot_kind(slot: u32) -> u32 {
    let base = params.lod_offsets.x;
    if slot < base { return SLOT_BASE; }
    let region = (slot - base) / params.lod_offsets.y;
    let within = (slot - base) % params.lod_offsets.y;
    if region >= 8u { return SLOT_DEAD; }
    let k = region % 4u;
    if region / 4u == params.lod_offsets.z {
        return select(SLOT_DEAD, SLOT_NOW, within < count_of(params.lod_counts, k));
    }
    return select(SLOT_DEAD, SLOT_BEFORE, within < count_of(params.lod_counts_prev, k));
}

// The partition rule: a tile draws at its level when the next finer band does
// not cover it and its owner at the level below is drawn at this level. A
// midpoint cell with one fine owner draws and is split per fragment. Across a
// band's cross-fade ring a tile is drawn in some pixels and not others
// (`distance-lod-fade`): it is listed when any pixel draws it, which is when
// its owner is inside the band's edge and its centre is not inside the finer
// band's ring, and the surface pass keeps its share of the pixels.
fn drawn(cell: Cell, part: Partition) -> bool {
    let level = cell.metadata.x >> 8u;
    let direction = cell.direction_height.xyz;
    if level < finest_level() && band_t(direction, level + 1u, part) >= 1.0 { return false; }
    if level > base_level() {
        return owner_fine_in(cell.owner_a.xyz, level, part) || owner_fine_in(cell.owner_b.xyz, level, part);
    }
    return true;
}

// Whether a cell both partitions draw is drawn the SAME by both: its owners'
// test (the split midpoint cell and its cut wall) and every side's test of
// the finer band (the wall down to a fine floor) agree. Such a cell is listed
// once for both; any other is listed once per partition that draws it
// (`detail-fade`). The neighbour is found as the vertex shader finds it.
fn same_in_both(cell: Cell, a: Partition, b: Partition) -> bool {
    let level = cell.metadata.x >> 8u;
    // Every pixel draws it the same under both: the owners' fades, the finer
    // band's fade at its centre (`distance-lod-fade`), and every side's wall.
    if level > base_level() {
        if abs(band_t(cell.owner_a.xyz, level, a) - band_t(cell.owner_a.xyz, level, b)) > 1e-6 { return false; }
        if abs(band_t(cell.owner_b.xyz, level, a) - band_t(cell.owner_b.xyz, level, b)) > 1e-6 { return false; }
    }
    if level < finest_level() {
        let axis = cell.direction_height.xyz;
        if abs(band_t(axis, level + 1u, a) - band_t(axis, level + 1u, b)) > 1e-6 { return false; }
        let degree = cell.metadata.x & 0xffu;
        for (var side = 0u; side < degree; side++) {
            let mid = normalize(cell.corners[side].xyz + cell.corners[(side+1u)%degree].xyz);
            let neighbor = normalize(2.0*mid - axis);
            if covered_by_finer_in(neighbor, level, a) != covered_by_finer_in(neighbor, level, b) { return false; }
        }
    }
    return true;
}

// The list entry for a cell: its index, and which partition it is drawn for
// in the top bits (PART_BOTH, PART_NEW or PART_OLD). Outside a dissolve every
// entry is PART_BOTH.
fn entry(index: u32, mark: u32) -> u32 {
    return index | (mark << PART_SHIFT);
}

// What one slot lists while a landing dissolves (`two-set-dissolve`), given
// whether the new and the old partition draw its cell and whether they draw
// it alike: one entry marked BOTH, or a NEW and an OLD one, or none. A base
// cell is drawn for either partition from its one record. A cell of the
// current set is drawn for the new partition; one of the old set, in the
// other half, for the old partition, which it held the frame before the
// landing. A fine cell both draw alike is drawn once, from the current set,
// and its twin in the old set stands aside: each twin answers from its own
// record, and a cell's position, corners and owners are the same floats in
// every set (`planet_lattice`), so the two answers agree.
struct Listing { now: bool, before: bool, both: bool }
fn listing(kind: u32, fading: bool, draws_now: bool, draws_before: bool, alike: bool) -> Listing {
    let both = !fading || (draws_now && draws_before && alike);
    if kind == SLOT_NOW { return Listing(draws_now && !both, false, draws_now && both); }
    if kind == SLOT_BEFORE { return Listing(false, fading && draws_before && !both, false); }
    // The base, or a slot an older test fixture lists with no halves.
    return Listing(draws_now && !both, fading && draws_before && !both, both && (draws_now || draws_before));
}
fn emit(index: u32, list: Listing) -> array<u32, 2> {
    // Unused entries are u32::MAX; the caller skips them.
    var out = array<u32, 2>(0xffffffffu, 0xffffffffu);
    if list.both { out[0] = entry(index, PART_BOTH); return out; }
    if list.now { out[0] = entry(index, PART_NEW); }
    if list.before { out[1] = entry(index, PART_OLD); }
    return out;
}

// ---- `intro-cutscene` design 41: the far forest's lattice. Every tree a
// coarse record covers stands as a billboard, rolled and placed as the
// finest record there will be. This block is the same text in
// planet_visibility.wgsl and planet_surface.wgsl
// (`shader_tests::the_far_forest_lattice_is_one_text`). ----
// `pbd_core::cell_key`'s packing of an exact key.
const KEY_FIRST_LEVEL: u32 = 8u;
const KEY_LEVEL_12_STRIDE: u32 = 4097u;
const KEY_LEVEL_12_MARK: u32 = 0x800000u;
// A far tree's list entry: the record's index in the low 21 bits, the
// tree's lattice offset from the record's centre (FAR_SIDE x FAR_SIDE,
// FAR_SPAN steps each way) above it, the partition mark in the top two.
const FAR_SPAN: i32 = 8;
const FAR_SIDE: u32 = 17u;
const FAR_CHILD_SHIFT: u32 = 21u;
const FAR_INDEX_MASK: u32 = 0x1fffffu;
// The far trees' draw: the far cards (the X and the crown cap) from here.
const FAR_TREE_FIRST_VERTEX: u32 = 524288u;
const FAR_TREE_VERTICES: u32 = 18u;
struct LatticePoint { face: u32, level: u32, i: u32, j: u32, ok: bool }
// `cell_key::unpack`, without its canonical check (the key was packed from
// a canonical address).
fn unpack_key(key: u32) -> LatticePoint {
    if (key >> 31u) != 0u { return LatticePoint(0u, 0u, 0u, 0u, false); }
    let field = (key >> 24u) & 3u;
    if (key & KEY_LEVEL_12_MARK) != 0u && field < 3u {
        let index = (field << 23u) | (key & 0x7fffffu);
        return LatticePoint(key >> 26u, 12u, index/KEY_LEVEL_12_STRIDE, index%KEY_LEVEL_12_STRIDE, true);
    }
    return LatticePoint(key >> 26u, field + KEY_FIRST_LEVEL, (key >> 12u) & 0xfffu, key & 0xfffu, true);
}
// `cell_key::old_hash`: a finest cell's tree id (`planet_lod::tree_id`).
fn lattice_hash(face: u32, level: u32, i: u32, j: u32) -> u32 {
    var h = (face*0x9e3779b9u) ^ (i*0x85ebca6bu) ^ (j*0xc2b2ae35u) ^ (level << 27u);
    h ^= h >> 15u;
    h = h*0x2c1b3c6du;
    return h ^ (h >> 12u);
}
// Whether the lattice point `(dq, dr)` steps from a coarse record's centre
// is the record's: nearer its centre than any neighbour's, the neighbours
// `2h` steps away along the six lattice directions. Half-open, so a point on
// the bisector between two records is one record's only. Doubled to stay in
// integers.
fn far_owns(dq: i32, dr: i32, h: i32) -> bool {
    let a = 2*dq + dr;
    let b = dq + 2*dr;
    let c = dr - dq;
    return a <= 2*h && b <= 2*h && c <= 2*h && a > -2*h && b > -2*h && c > -2*h;
}
// The icosahedron `pbd_core::topology::icosahedron` subdivides, normalised.
const ICO_A: f32 = 0.5257311;
const ICO_B: f32 = 0.8506508;
var<private> ICO_VERTS: array<vec3<f32>,12> = array<vec3<f32>,12>(
    vec3(-ICO_A, ICO_B, 0.0), vec3(ICO_A, ICO_B, 0.0), vec3(-ICO_A, -ICO_B, 0.0), vec3(ICO_A, -ICO_B, 0.0),
    vec3(0.0, -ICO_A, ICO_B), vec3(0.0, ICO_A, ICO_B), vec3(0.0, -ICO_A, -ICO_B), vec3(0.0, ICO_A, -ICO_B),
    vec3(ICO_B, 0.0, -ICO_A), vec3(ICO_B, 0.0, ICO_A), vec3(-ICO_B, 0.0, -ICO_A), vec3(-ICO_B, 0.0, ICO_A));
var<private> ICO_FACES: array<vec3<u32>,20> = array<vec3<u32>,20>(
    vec3(0u, 11u, 5u), vec3(0u, 5u, 1u), vec3(0u, 1u, 7u), vec3(0u, 7u, 10u), vec3(0u, 10u, 11u),
    vec3(1u, 5u, 9u), vec3(5u, 11u, 4u), vec3(11u, 10u, 2u), vec3(10u, 7u, 6u), vec3(7u, 1u, 8u),
    vec3(3u, 9u, 4u), vec3(3u, 4u, 2u), vec3(3u, 2u, 6u), vec3(3u, 6u, 8u), vec3(3u, 8u, 9u),
    vec3(4u, 9u, 5u), vec3(2u, 4u, 11u), vec3(6u, 2u, 10u), vec3(8u, 6u, 7u), vec3(9u, 8u, 1u));
// `cell_key::direction`: down the face's triangle, keeping the child that
// holds the point, one normalised midpoint per level.
fn lattice_direction(face: u32, level: u32, i: u32, j: u32) -> vec3<f32> {
    let f = ICO_FACES[min(face, 19u)];
    var c0 = ICO_VERTS[f.x];
    var c1 = ICO_VERTS[f.y];
    var c2 = ICO_VERTS[f.z];
    var side = 1u << level;
    var w = vec3<u32>(side - i - j, i, j);
    for (var k = 0u; k < 32u; k++) {
        if w.x == side { return c0; }
        if w.y == side { return c1; }
        if w.z == side { return c2; }
        if side <= 1u { return c0; }
        let half = side/2u;
        let m01 = normalize(c0 + c1);
        let m12 = normalize(c1 + c2);
        let m20 = normalize(c2 + c0);
        if w.x >= half {
            c1 = m01; c2 = m20; w.x -= half;
        } else if w.y >= half {
            c0 = m01; c2 = m12; w.y -= half;
        } else if w.z >= half {
            c0 = m20; c1 = m12; w.z -= half;
        } else {
            c0 = m12; c1 = m20; c2 = m01;
            w = vec3<u32>(half - w.x, half - w.y, half - w.z);
        }
        side = half;
    }
    return c0;
}
// The finest lattice point a far tree stands on: the record's own point at
// the finest level, offset by its entry's step. `ok` false off the face's
// inside (a point on an icosahedron edge belongs to whichever face the
// finest record was laid from).
fn far_point(record: LatticePoint, finest: u32, child: u32) -> LatticePoint {
    let s = finest - record.level;
    let dq = i32(child/FAR_SIDE) - FAR_SPAN;
    let dr = i32(child%FAR_SIDE) - FAR_SPAN;
    let i = (i32(record.i) << s) + dq;
    let j = (i32(record.j) << s) + dr;
    let side = i32(1u << finest);
    let ok = record.ok && i > 0 && j > 0 && i + j < side;
    return LatticePoint(record.face, finest, u32(max(i, 0)), u32(max(j, 0)), ok);
}
// ---- end of the far forest's lattice ----

fn in_frustum(center: vec3<f32>, radius: f32) -> bool {
    // WebGPU clip volume is -w <= x,y <= w and 0 <= z <= w. Using
    // homogeneous planes also covers reverse-Z and an infinite far plane:
    // a degenerate far plane has zero normal and cannot reject a sphere.
    let rows = transpose(params.clip_from_body);
    let planes = array<vec4<f32>,6>(rows[3]+rows[0], rows[3]-rows[0],
        rows[3]+rows[1], rows[3]-rows[1], rows[2], rows[3]-rows[2]);
    for (var i=0u; i<6u; i++) {
        let plane = planes[i];
        if dot(plane,vec4(center,1.)) < -(radius+0.01)*length(plane.xyz) { return false; }
    }
    return true;
}

// A segment from `a` to `b` thickened by `radius` (a capsule): out only when
// both ends are past one plane by more than the radius.
fn in_frustum_segment(a: vec3<f32>, b: vec3<f32>, radius: f32) -> bool {
    let rows = transpose(params.clip_from_body);
    let planes = array<vec4<f32>,6>(rows[3]+rows[0], rows[3]-rows[0],
        rows[3]+rows[1], rows[3]-rows[1], rows[2], rows[3]-rows[2]);
    for (var i=0u; i<6u; i++) {
        let plane = planes[i];
        let margin = -(radius+0.01)*length(plane.xyz);
        if dot(plane,vec4(a,1.)) < margin && dot(plane,vec4(b,1.)) < margin { return false; }
    }
    return true;
}

fn terrain_bound(cell: Cell, center: vec3<f32>, top: f32) -> f32 {
    var radius_squared = 0.0;
    // Bound every cap and exposed wall endpoint, including the bottom of a
    // cliff. Testing only the centre would pop cells along the viewport edge.
    let degree = cell.metadata.x & 0xffu;
    for (var i=0u; i<degree; i++) {
        let a = cell.corners[i].xyz;
        let b = cell.corners[(i+1u)%degree].xyz;
        let lower = min(top,params.settings.x+cell.corners[i].w);
        let cap = a*top-center;
        let wall_a = a*lower-center;
        let wall_b = b*lower-center;
        radius_squared = max(radius_squared,max(dot(cap,cap),max(dot(wall_a,wall_a),dot(wall_b,wall_b))));
    }
    return sqrt(radius_squared);
}

@compute @workgroup_size(128)
fn compact_visible(@builtin(global_invocation_id) id: vec3<u32>) {
    // Capacities cover the whole dispatch before any counts can be published;
    // malformed bindings must not create partial generations or invalid IDs.
    let count = u32(params.settings.y);
    // A sun cascade (`sun-shadows` decision 3) lists what casts into its box:
    // the terrain, the trees and the column tier, the camera's detail levels,
    // and no horizon, since a ridge past the camera's horizon still shades
    // what the camera sees. No sea sheet and no clutter.
    let cascade = params.fade.w > 0.5;
    // The terrain and foliage lists take a cell twice while a landing
    // cross-fades, once per partition (`detail-fade`), so they hold two.
    if arrayLength(&cells)<count || arrayLength(&visible)<2u*count || arrayLength(&foliage)<2u*count || arrayLength(&column)<count { return; }
    if arrayLength(&near) < NEAR_SPECIES*NEAR_CAP { return; }
    // The sea list takes a cell twice as well, once per partition.
    if !cascade && (arrayLength(&water)<2u*count || arrayLength(&clutter)<count) { return; }
    if id.x >= count { return; }
    let kind = slot_kind(id.x);
    if kind == SLOT_DEAD { return; }
    let cell = cells[id.x];
    let degree = cell.metadata.x & 0xffu;
    if degree<5u || degree>6u { return; }
    let now_part = partition_of(PART_NEW);
    let before_part = partition_of(PART_OLD);
    let fading = params.fade.z > 0.5;
    let draws_now = drawn(cell, now_part);
    let draws_before = fading && drawn(cell, before_part);
    // A cell whose record the landing changed (`lod-handover`: the column
    // tier's, entering or leaving it) is marked in both sets with the
    // dissolve's handover bit, `lod_offsets.w`: drawn from each set's own
    // record, it dissolves rather than switching to the new one at once.
    let handed = fading && params.lod_offsets.w != 0u && (cell.spare.z & params.lod_offsets.w) != 0u;
    let alike = draws_now && draws_before && !handed && same_in_both(cell, now_part, before_part);
    let ground = listing(kind, fading, draws_now, draws_before, alike);
    // Nothing of this slot is drawn: neither partition draws its cell, or it
    // is the old set's twin of a cell the current set draws for both. Its
    // tree, if any, goes with it (a tree two partitions draw alike is the
    // current set's to list).
    if !(ground.now || ground.before || ground.both) { return; }
    // Only the current set and the base draw for the new partition: the sea
    // sheet, the clutter and the columns are the new partition's alone.
    let now = draws_now && kind != SLOT_BEFORE;
    let radius = params.settings.x;
    let camera_radius = length(params.camera.xyz);
    // The angular horizons of camera and raised terrain overlap. Include a
    // column/foliage margin and base the occluder below the sea surface.
    let occluder = radius - 8.0;
    let top = radius + max(cell.direction_height.w,0.0) + 20.0;
    // cos(acos(a)+acos(b)+0.018), expanded by angle addition. Inputs are
    // in [0,1], so both angle sines are their nonnegative square roots.
    // (1-c)*(1+c) retains precision near c=1. The tiny downward allowance
    // makes rounding at the horizon conservative rather than hiding a cell.
    let ca = clamp(occluder/max(camera_radius,occluder),0.0,1.0);
    let cb = clamp(occluder/top,0.0,1.0);
    let sa = sqrt(max((1.0-ca)*(1.0+ca),0.0));
    let sb = sqrt(max((1.0-cb)*(1.0+cb),0.0));
    let horizon_cosine = (ca*cb-sa*sb)*0.9998380043739528
        - (sa*cb+ca*sb)*0.017999028015746276 - 0.000002;
    let facing = dot(cell.direction_height.xyz, params.camera.xyz/max(camera_radius,1.0));
    if !cascade && facing < horizon_cosine { return; }
    // Every invocation emits at most once, capacity equals authoritative cell
    // count. No partial geometry generation can be published on overflow.
    // The terrain cap sits at its real height, the seabed included; the water
    // sheet over a submerged cell is listed separately at the sheet radius.
    let surface_radius = radius + cell.direction_height.w;
    let center = cell.direction_height.xyz*surface_radius;
    if (ground.now || ground.before || ground.both) && in_frustum(center,terrain_bound(cell,center,surface_radius)) {
        let entries = emit(id.x, ground);
        for (var e = 0u; e < 2u; e++) {
            if entries[e] != 0xffffffffu {
                let slot = atomicAdd(&args[0].instance_count,1u);
                visible[slot] = entries[e];
            }
        }
    }
    // The sea sheet over a submerged cell is listed by the ground's rows, so
    // at a landing it dissolves with the seabed under it rather than taking
    // the new partition's coastline at once (`two-set-dissolve`). The clutter
    // and the columns are drawn for the current partition only.
    // Not over a pit dug below sea level that the sea has not reached: its
    // column says dry (`volumetric-water` phase 2, the record's
    // `DRY_SHEET_BIT` in `spare.z`).
    // Under the high-water line (`lod_spare.w`, `planet_terrain::high_water_m`,
    // the sea's level: `no-tides`), so the sheet runs on to the shore
    // (`ocean-environments` B7); where the ground stands over the sheet, the
    // ground hides it.
    // Or a river's water over a far cell (`spare.w`, design 13).
    // And over every cell the sea's surface reaches whatever
    // its ground's or roof's height (`SEA_REACH_BIT`, 4u: a cavern under a
    // bank opening onto the sea, `ocean-environments` B22); the Rust
    // `planet::column::sheet_listed` is this test for the CPU's readers.
    if !cascade && (cell.direction_height.w < params.lod_spare.w
        && (cell.spare.z & 2u) == 0u || (cell.spare.z & 4u) != 0u || cell.spare.w != 0u) {
        // A far river's sheet stands at its own surface, metres over the sea
        // (`water.wgsl`'s vertex: over the cell's ground by a hair at least),
        // not on the sea's sphere: tested there, a river a hundred metres up
        // was culled wherever the sea's level under it was out of the view,
        // which from its bank is every cell within a few hundred metres
        // (`river-cache` design 7).
        var sea = params.water_absorption.w;
        if cell.spare.w != 0u {
            sea = radius + max(bitcast<f32>(cell.spare.w), cell.direction_height.w + 0.05);
        }
        let sheet = cell.direction_height.xyz*sea;
        var reach = 0.0;
        for (var i=0u; i<degree; i++) {
            reach = max(reach, distance(cell.corners[i].xyz*sea, sheet));
        }
        // The swell lifts a vertex by at most a few metres; 4 m covers it.
        if in_frustum(sheet, reach + 4.0) {
            let entries = emit(id.x, ground);
            for (var e = 0u; e < 2u; e++) {
                if entries[e] != 0xffffffffu {
                    let slot = atomicAdd(&args[2].instance_count,1u);
                    water[slot] = entries[e];
                }
            }
        }
    }
    // The largest authored tree fits inside 15 m of its base. Keep a tree
    // whose crown enters the frustum even when its terrain cap is outside.
    // A tree is listed by the ground's rows: once for both partitions only
    // where they draw its cell alike, so its dither dissolves at a landing
    // rather than jumping to the new partition's (`two-set-dissolve`).
    let tree_now = has_nearby_foliage(cell,center,now_part);
    let tree_before = draws_before && has_nearby_foliage(cell,center,before_part);
    let trees = listing(kind, fading, tree_now, tree_before, alike);
    if (trees.now || trees.before || trees.both) && in_frustum(center,bitcast<f32>(params.flora_world.z)) {
        let entries = emit(id.x, trees);
        // Inside the near ring, the near model as well (design 10.4): it
        // cross-fades with the mid cards across the ring's last 0.3.
        let close = distance(params.camera.xyz, center) < params.flora_more.z;
        let species = tree_species(cell.spare.x, cell.metadata.y);
        for (var e = 0u; e < 2u; e++) {
            if entries[e] != 0xffffffffu {
                let slot = atomicAdd(&args[1].instance_count,1u);
                foliage[slot] = entries[e];
                if close {
                    let k = atomicAdd(&args[5u + species].instance_count, 1u);
                    // The ring's 60 m ceiling keeps a region under its cap; a
                    // tree past it would read the next species' list.
                    if k < NEAR_CAP { near[species*NEAR_CAP + k] = entries[e]; }
                }
            }
        }
    }
    // `intro-cutscene` design 41 (owner: "you should have dense billboard
    // trees like the other planets, then trees get replaced with detailed
    // ones close up"): every other tree a coarse record covers, as the far
    // cards, rolled and placed as the finest record there will be. Listed by
    // the ground's rows, so a landing dissolves them as it does the trees.
    // Not into the sun's cascades: they take the shadows, not cast them.
    let level = cell.metadata.x >> 8u;
    if !cascade && level + 3u >= finest_level() && level < finest_level() {
        let reach = 1.2087*radius/f32(1u << level);
        let far_now = far_ground(cell, center, now_part, reach);
        let far_before = draws_before && far_ground(cell, center, before_part, reach);
        let rows = listing(kind, fading, far_now, far_before, alike);
        let record = unpack_key(cell.spare.y);
        if (rows.now || rows.before || rows.both) && record.ok && record.level == level
            && in_frustum(center, reach + bitcast<f32>(params.flora_world.z))
            && distance(lattice_direction(record.face, record.level, record.i, record.j), cell.direction_height.xyz) < 1e-4 {
            let entries = emit(id.x, rows);
            let h = i32(1u << (finest_level() - level - 1u));
            for (var dq = -2*h; dq <= 2*h; dq++) {
                for (var dr = -2*h; dr <= 2*h; dr++) {
                    if (dq == 0 && dr == 0) || !far_owns(dq, dr, h) { continue; }
                    let child = u32(dq + FAR_SPAN)*FAR_SIDE + u32(dr + FAR_SPAN);
                    let p = far_point(record, finest_level(), child);
                    if !p.ok || !far_tree_rolls(lattice_hash(p.face, p.level, p.i, p.j), cell.metadata.y) { continue; }
                    for (var e = 0u; e < 2u; e++) {
                        if entries[e] != 0xffffffffu {
                            let slot = atomicAdd(&args[20].instance_count, 1u);
                            if slot < arrayLength(&far) {
                                far[slot] = (entries[e] & ~PART_MASK) | (child << FAR_CHILD_SHIFT)
                                    | (entries[e] & FAR_INDEX_MASK);
                            }
                        }
                    }
                }
            }
        }
    }
    // A clutter bound is the cell's own hexagon and the tallest piece standing
    // on it, which is a couple of metres rather than a tree's fifteen.
    if now && !cascade && has_clutter(cell,center) && in_frustum(center,4.) {
        let slot = atomicAdd(&args[3].instance_count,1u);
        clutter[slot] = id.x;
    }
    // A column's faces all lie between the bedrock floor of the span and the
    // cap, so the bound is the cap's own hexagon plus that depth. Loose on
    // purpose: the tier is a few thousand cells inside ninety metres, so the
    // tight bound - which would mean binding the runs to this pass as well -
    // buys nothing a profile could see.
    // `gpu-cuts` 1: tested as what it is, a segment from the span's floor to
    // its cap thickened by the cap's own bound, not a sphere round the cap as
    // wide as the whole span: that sphere was 145 m or more for every column,
    // so every column of the tier was drawn into every cascade and the
    // camera's view whatever it looked at. The segment's test is exact for
    // that shape and never rejects a face the sphere kept in view.
    if now && has_column(cell,center) {
        let floor_at = cell.direction_height.xyz*(radius + COLUMN_BASE_M);
        if in_frustum_segment(floor_at,center,terrain_bound(cell,center,surface_radius)) {
            let slot = atomicAdd(&args[4].instance_count,1u);
            // A handed cell's faces are the new set's: they dissolve in.
            column[slot] = entry(id.x, select(PART_BOTH, PART_NEW, handed));
        }
    }
}
