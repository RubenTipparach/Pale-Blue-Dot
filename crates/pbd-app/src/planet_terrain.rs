//! Stable generation inputs shared by the flight clearance policy and GPU
//! upload. The GPU shades derived geometry; it never decides terrain heights.

use bevy::prelude::*;
use pbd_core::planet_gen::{self, Biome, TerrainConfig};
use pbd_core::terrain::Material;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// Tenebris's sea-level radius in metres, which every saved world has. It
/// sits on the gold-standard ladder `R = 300 m * 2^(L - 7)`: level 11
/// underfoot gives the 2.833 m Tenebris tile (see `lod::tile_width_m` and the
/// CLAUDE.md rule on hex size). The live planet's is [`planet_radius`].
pub const TENEBRIS_RADIUS: f32 = 4_800.0;
/// Tenebris's finest level, which every saved world's cells are keyed at.
pub const TENEBRIS_FINEST_LEVEL: u8 = 11;

/// The live planet's radius, as `f32` bits, and its finest level: its
/// generator's (`intro-cutscene` design 23x), switched with it. Kept apart
/// from [`CHOSEN`] so the hot paths read one atomic, not the carried table.
static RADIUS_BITS: AtomicU32 = AtomicU32::new(TENEBRIS_RADIUS.to_bits());
static FINEST: AtomicU8 = AtomicU8::new(TENEBRIS_FINEST_LEVEL);

/// The live planet's sea-level radius in metres: its generator's
/// (`TerrainConfig::radius_m`), Tenebris's 4,800 m unless the intro
/// cutscene has put another world in its place.
#[inline]
pub fn planet_radius() -> f32 {
    if let Some(pin) = world_pin() {
        return pin.radius;
    }
    f32::from_bits(RADIUS_BITS.load(Ordering::Relaxed))
}

/// The live planet's finest level, the one a player stands on and edits:
/// its generator's (`TerrainConfig::finest_level`), 11 on Tenebris.
#[inline]
pub fn planet_finest_level() -> u8 {
    if let Some(pin) = world_pin() {
        return pin.finest;
    }
    FINEST.load(Ordering::Relaxed)
}

/// Threads with a world pinned ([`Pin`]): none, and a read never looks.
static PINS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// The world this thread builds while a [`Pin`] is entered on it.
    static PIN: std::cell::Cell<Option<WorldPin>> = const { std::cell::Cell::new(None) };
}

/// What of one world the terrain reads from the live planet's switch.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WorldPin {
    version: u32,
    radius: f32,
    finest: u8,
    sheets: [u32; 8],
}

#[inline]
fn world_pin() -> Option<WorldPin> {
    if PINS.load(Ordering::Relaxed) == 0 {
        return None;
    }
    PIN.with(std::cell::Cell::get)
}

/// A world other than the live one, as a build for it reads it
/// (`intro-cutscene` design 27): its generator, radius, finest level and
/// biome sheets, its towns' ground and its road cells. Entered on a thread,
/// that thread reads them in place of the live planet's process-wide ones,
/// so a world can be built ahead while another is played; the build's own
/// worker threads carry it ([`carry`]).
#[derive(Clone)]
pub struct Pin {
    world: WorldPin,
    ground: Option<std::sync::Arc<pbd_core::settlement::ground::Ground>>,
    cleared: Option<std::sync::Arc<pbd_core::roads::Cleared>>,
}

/// While it lives, its thread reads the pinned world.
pub struct PinGuard {
    was: Option<WorldPin>,
    _ground: pbd_core::settlement::ground::GroundPin,
    _cleared: pbd_core::roads::ClearedPin,
}

impl Drop for PinGuard {
    fn drop(&mut self) {
        PIN.with(|p| p.set(self.was));
        PINS.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Pin {
    /// The world `version` makes, drawn from `sheets` (`None` its own),
    /// with that ground and those road cells.
    pub fn new(
        version: u32,
        sheets: Option<[&str; 8]>,
        ground: Option<std::sync::Arc<pbd_core::settlement::ground::Ground>>,
        cleared: Option<std::sync::Arc<pbd_core::roads::Cleared>>,
    ) -> Result<Self, String> {
        let config = carried(version)
            .ok_or_else(|| format!("no terrain generator version {version} in this build"))?;
        Ok(Self {
            world: WorldPin {
                version,
                radius: config.radius_m,
                finest: config.finest_level,
                sheets: std::array::from_fn(|k| sheets.map_or(NO_SHEET, |s| sheet_index(s[k]))),
            },
            ground,
            cleared,
        })
    }

    /// This thread's pin, if one is entered, to carry to threads it starts.
    pub fn here() -> Option<Self> {
        let world = world_pin()?;
        Some(Self {
            world,
            ground: pbd_core::settlement::ground::pinned().flatten(),
            cleared: pbd_core::roads::pinned_cleared().flatten(),
        })
    }

    /// Read this world on this thread until the guard drops.
    pub fn enter(&self) -> PinGuard {
        PINS.fetch_add(1, Ordering::AcqRel);
        let was = PIN.with(|p| p.replace(Some(self.world)));
        PinGuard {
            was,
            _ground: pbd_core::settlement::ground::pin(self.ground.clone()),
            _cleared: pbd_core::roads::pin_cleared(self.cleared.clone()),
        }
    }

    /// The generator it is.
    pub fn version(&self) -> u32 {
        self.world.version
    }
}

/// `f` made to run under the calling thread's pin, if it has one: for a
/// build's worker threads.
pub fn carry<R>(f: impl FnOnce() -> R + Send) -> impl FnOnce() -> R + Send {
    let pin = Pin::here();
    move || {
        let _guard = pin.as_ref().map(Pin::enter);
        f()
    }
}

/// Vertical quantum of the surface, in metres: one column cap sits this far
/// above the next. It is the world's height resolution, so it belongs beside
/// the radius rather than inline in the generator. One metre is the Tenebris
/// cell height, and the walker's step is sized off it.
pub const ELEVATION_STEP: f32 = 1.0;

/// The generator the planet is made by, and its version: Tenebris's, ported
/// into `pbd_core::planet_gen` with the heights authored for this body, at
/// the version the open world was made with (`bigger-biomes` decisions 6 and
/// 8). An old world keeps its generator (survey B3, and CLAUDE.md "Saved
/// games survive every change"), so opening a world of another version
/// switches it, in place, while no world is being played; until then, and in
/// a test, it is the current generator.
static CHOSEN: AtomicU32 = AtomicU32::new(pbd_core::terrain::GENERATOR_VERSION);

/// How many times the generator has been switched: work begun on one planet
/// and landing on another says so by it (`LodRefresh`).
static EPOCH: AtomicU64 = AtomicU64::new(0);

/// Every version this build carries, as `&'static`, so a reader holds a
/// config that cannot change under it whatever is switched afterwards.
fn carried(version: u32) -> Option<&'static TerrainConfig> {
    static TABLE: OnceLock<Vec<(u32, &'static TerrainConfig)>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            // Tenebris's versions, which a save names, and the other worlds'
            // generators (`intro-cutscene` 23t), which only the cutscene's
            // visits switch to.
            (0..=pbd_core::terrain::GENERATOR_VERSION)
                .chain(planet_gen::worlds::ALL)
                .filter_map(|v| {
                    TerrainConfig::for_generator(v).map(|config| (v, &*Box::leak(Box::new(config))))
                })
                .collect()
        })
        .iter()
        .find(|(v, _)| *v == version)
        .map(|(_, config)| *config)
}

/// The finest level of any generator this build carries: what the planet's
/// buffers are sized for, so a switch of world never outgrows them.
pub fn largest_finest_level() -> u8 {
    (0..=pbd_core::terrain::GENERATOR_VERSION)
        .chain(planet_gen::worlds::ALL)
        .filter_map(carried)
        .map(|config| config.finest_level)
        .max()
        .unwrap_or(TENEBRIS_FINEST_LEVEL)
}

/// The generator config the planet is made by.
pub fn terrain_config() -> &'static TerrainConfig {
    carried(generator_version()).expect("the chosen generator is one this build carries")
}

/// The generator version the planet is made by.
pub fn generator_version() -> u32 {
    if let Some(pin) = world_pin() {
        return pin.version;
    }
    CHOSEN.load(Ordering::Acquire)
}

/// The count of switches so far, for work that must not land on another
/// planet than the one it began on.
pub fn terrain_epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

/// Make the planet the given version's, for the world about to open. Called
/// at launch and by a load, never while a world is being played. Says whether
/// the version changed, which is whether the planet has to be rebuilt; a
/// version this build does not carry is refused, and says why.
pub fn switch_generator(version: u32) -> Result<bool, String> {
    let config = carried(version)
        .ok_or_else(|| format!("no terrain generator version {version} in this build"))?;
    // The size first: a reader that sees the new generator sees its size.
    RADIUS_BITS.store(config.radius_m.to_bits(), Ordering::Release);
    FINEST.store(config.finest_level, Ordering::Release);
    let was = CHOSEN.swap(version, Ordering::AcqRel);
    if was != version {
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }
    Ok(was != version)
}

/// Quantized terrain elevation above sea level, in metres, on a unit ray.
/// Normalizing here also makes the collision query safe for arbitrary poses.
pub fn surface_height(direction: Vec3) -> f32 {
    let d = direction.normalize_or(Vec3::Y);
    // The column's own rule, so a cap and the column top under it are one
    // number: `column::surface_m` floors to the layer, and the layer is the
    // elevation step.
    pbd_core::column::surface_m(terrain_config(), d)
}
// The record's step and the column's layer are the same metre; if the step
// ever moves, `surface_height` has to quantise to it rather than to the layer.
const _: () = assert!(ELEVATION_STEP == 1.0);

/// Solid terrain or water surface radius for assisted-flight clearance.
pub fn terrain_radius(direction: Vec3) -> f32 {
    planet_radius() + surface_height(direction).max(0.)
}

/// What the record hands the shaders about a cell's surface: the material
/// index in the low byte and the biome in the next one. The shader's table is
/// the authority for what each material draws (0 seabed, 1 beach, 2 pasture,
/// 3 jungle, 4 desert, 5 stone, 6 snow, 7 marsh); the biome is what the
/// foliage pass reads for its density and the tree for its height, which is
/// how the reference keys both. Two facts in one word because they are
/// written and read together and a cell has exactly one of each.
/// The generator's river carve at a direction, for anything that needs to
/// find a watercourse rather than infer one from a height.
pub fn river_channel(cfg: &TerrainConfig, direction: Vec3) -> f32 {
    planet_gen::river_channel(cfg, direction.normalize_or(Vec3::Y))
}

///
/// Bit [`CLEARED_BIT`] is set in a town's footprint (`cities-in-the-world`
/// decision 3) and on a road cell (`townsfolk` design 10a): the foliage
/// pass grows no tree there.
///
/// Bit [`FLOODED_BIT`] is set where the top is under the high-water line
/// ([`high_water_m`], `flora-v2` 12.11): nothing grows there.
///
/// Bit [`pbd_core::flora::BEACH_BACK_BIT`] is set on the dry ground just
/// behind a warm beach (`planet_gen::beach_back`, `flora-v2` 12.13): its
/// trees are the beach's acacias.
///
/// Bits 17 to 23 are the mountains' (`mountain-ground`): the tree line's
/// thinning and krummholz (version 15, `pbd_core::flora::TREE_LINE_SHIFT`),
/// and the draw-time scree and flat bits (every world). Off the mountains
/// they are a forest edge's band (`intro-cutscene` design 58,
/// `pbd_core::forest_edge`): its density level and its other side's biome.
pub fn surface_code(direction: Vec3, height: f32) -> u32 {
    let d = direction.normalize_or(Vec3::Y);
    let cfg = terrain_config();
    let biome = planet_gen::biome_at(cfg, d, height);
    // A town's footprint, or a road (`townsfolk` design 10a): no tree.
    let road = pbd_core::roads::cleared(d);
    // A garden world's farm (`intro-cutscene` 23y): open ground, no wild tree.
    let farm = cfg.farms.is_some_and(|f| f.within(cfg, d));
    let cleared = pbd_core::settlement::ground::cleared(cfg, d) || road || farm;
    let back = planet_gen::beach_back(cfg, d, height, biome);
    // A sea cell's top far off is drawn from its own sheet, as the column
    // draws it near (`ocean-environments` B24).
    let own = pbd_core::column::own_sheet(planet_gen::top_material(cfg, d, height.floor()))
        .map_or(0, |name| sheet_index(name) + 1);
    // `mountain-ground`: the tree line (version 15) and the draw-time
    // relief (every world), on a Mountains cell only.
    let (thin, krummholz) = pbd_core::mountain::tree_line(cfg, height, biome);
    let relief = pbd_core::mountain::draw_relief(cfg, d, height, biome);
    // `intro-cutscene` design 58: a forest edge's band, off the mountains
    // (bits 17 to 23 are the mountains' there); not on a beach's back,
    // whose trees are the beach's.
    let band = if back {
        0
    } else {
        pbd_core::forest_edge::word_bits(cfg, d, height, biome)
    };
    material_index(d, height, biome)
        | band
        | thin << pbd_core::flora::TREE_LINE_SHIFT
        | u32::from(krummholz) << pbd_core::flora::KRUMMHOLZ_BIT
        | u32::from(relief.scree) << pbd_core::flora::SCREE_BIT
        | u32::from(relief.flat) << pbd_core::flora::FLAT_BIT
        | own << PLACED_SHEET_SHIFT
        | (biome as u32) << 8
        | u32::from(back) << pbd_core::flora::BEACH_BACK_BIT
        | u32::from(cleared) << CLEARED_BIT
        | u32::from(height < high_water_m()) << FLOODED_BIT
        | u32::from(road || pbd_core::roads::paving::bare(d)) << ROAD_BIT
}

/// The bit of a record's material word that says a road lies on the cell
/// (`townsfolk` design 33), or one the player marked or paved (design 44):
/// the clutter pass grows no pixel tufts there.
/// `planet_surface.wgsl` reads it.
pub const ROAD_BIT: u32 = 30;
const _: () = assert!(PLACED_SHEET_SHIFT + 4 <= ROAD_BIT);

/// The bit of a record's material word that says no tree grows on it.
/// `planet_visibility.wgsl`'s foliage pass reads it.
pub const CLEARED_BIT: u32 = 24;

/// Where a record's material word carries the sheet its PLACED top is drawn
/// from, plus one, in four bits; nought for a generated top, which takes its
/// biome's (`placed-blocks-keep-material`, `planet::column::placed_sheet`).
/// `planet_surface.wgsl` reads it for the cap.
pub const PLACED_SHEET_SHIFT: u32 = 26;
const _: () = assert!(PLACED_SHEET_SHIFT > FLOODED_BIT && PLACED_SHEET_SHIFT + 4 <= 30);

/// The placed-sheet field's spare value: "this stone is ore" (`flora-v2`
/// design 12.12). A sheet plus one is 1 to 14 (the two sheets past those
/// are never marked), so 15 is never a sheet; a
/// layer marked with it keeps the stone's render code and is drawn from its
/// biome's stone tile with ore flecks. Generated veins and placed ore both
/// carry it ([`crate::planet::column::drawn_sheet_mark`]).
pub const ORE_SHEET: u32 = 15;
// The sheets past the fourteenth (Sequoia's and Solaria's own, design 23y)
// never reach the mark: `planet::column::placed_sheet` gives them nought.
const _: () = assert!(TILESETS.len() <= 16 && ORE_SHEET < 16);

/// The bit of a record's material word that says water stands on the cell,
/// so nothing grows there (`flora-v2` 12.11).
pub const FLOODED_BIT: u32 = pbd_core::flora::FLOODED_BIT;

/// The high-water line, metres over the radius: a top under it has water
/// standing on it, and grows nothing. The sea's level (`no-tides` design 3):
/// the sea has no tide, the column's own sea stands to this level, and the
/// half metre between it and the drawn sheet (`depth_offset_m`) is the
/// waves' margin at a shore, where a wave is held to 0.6 of the depth.
pub fn high_water_m() -> f32 {
    terrain_config().sea_level_m
}

/// The record's code for a top with water standing on it, already
/// [`Material::drowned`] (`flora-v2` 12.10): sand is the seabed's (0), as
/// sand below the sea is, so no beach tree stands in a river's mouth; the
/// rest as they are drawn anywhere. A RECORD code only: in a column's
/// per-layer words nought is air.
pub fn bed_code(drowned: Material) -> u32 {
    match drowned {
        Material::Sand => 0,
        other => render_code(other),
    }
}

/// Which of `planet_surface.wgsl`'s material codes a material is drawn in.
///
/// ONE table, because a cave wall of stone and a mountain top of stone are the
/// same rock and two tables would eventually disagree about it. What the surface
/// adds on top of this is the handful of decisions that need a BIOME or a sea
/// level, which a face underground has neither of.
pub fn render_code(material: Material) -> u32 {
    match material {
        // Desert sand is sand's code, drawn from the desert sheet as a placed
        // block (`sand-tiles` design 5).
        Material::Sand | Material::DesertSand => 1,
        Material::Stone | Material::Rock | Material::Ore => 5,
        Material::Snow => 6,
        Material::JungleGrass => 3,
        // Water is its OWN code, and air is nought. They shared nought until
        // the day something had to ask a layer whether it was wet: the
        // material buffer could not tell a flooded cell from an empty one, so
        // every reader fell back to the radius and tinted dry caves as sea.
        Material::Water => WATER,
        Material::Air => 0,
        // Earth. It was drawn as the sward for as long as it shared a code
        // with grass, so a dirt layer under the turf and a cave wall cut
        // through one both came out green; and the material actually named
        // dirt shared the SAND code, so a mud flat was drawn as beach.
        Material::Soil | Material::Dirt => DIRT,
        // `farming-and-smelting`: the last two codes of the four bits.
        Material::Tilled => TILLED,
        Material::Forge => FORGE,
        // `tool-crafting` decision 5: the local trees' wood, the code a
        // trunk is drawn in, so the full four-bit word need not widen.
        Material::Workbench | Material::Carpenter | Material::DraftingTable => WOOD,
        // The gravel stations (`townsfolk` design 41): the workbench's timber.
        Material::Grinder | Material::Mixer => WOOD,
        // Survival's stations (`survival-mode` design 17, 18): the tanning
        // rack's timber, the still's stone pot, each with its model stood
        // on it (`farm::show`).
        Material::TanningRack => WOOD,
        Material::Still => 5,
        // A chest (`storage-chests` design 1): the workbench's wood, with an
        // iron hasp stood on it (`farm::show`).
        Material::Chest => WOOD,
        // Early power's blocks (`early-power`): modelled, so the terrain
        // draws none of them; the mills and the pole are timber, the stove
        // and the boiler iron on stone.
        Material::Windmill | Material::WaterMill | Material::PowerPole => WOOD,
        Material::ElectricStove | Material::Boiler => 5,
        // Early automation's blocks (`early-automation`): modelled, drawn
        // by none of the terrain; timber, the switches and drive iron.
        Material::Hopper
        | Material::Bin
        | Material::Chute
        | Material::SawBench
        | Material::Noria
        | Material::Flume
        | Material::FeedHopper
        | Material::FishTrap
        | Material::ElectricFence
        | Material::Belt
        | Material::AqueductLoader
        | Material::AqueductUnloader
        | Material::AqueductGate => WOOD,
        Material::DaylightSwitch | Material::Lever | Material::BeltDrive => 5,
        // Advanced smelting's stations (`advanced-smelting`): modelled, drawn
        // by none of the terrain; brick and stone, the loom timber.
        Material::CokeOven
        | Material::BlastFurnace
        | Material::AdvancedBlastFurnace
        | Material::RollingMill
        | Material::SteamBoiler
        | Material::SteamEngine
        | Material::GlassKiln
        | Material::TarKiln => 5,
        Material::Loom => WOOD,
        // A beaver's sticks (B25): the bark of the local trees, as the
        // workbench is drawn.
        Material::Sticks => WOOD,
        // The sea's cells (`ocean-environments` B24), each an existing code
        // drawn from its own sheet (`column::own_sheet`): reef rock and
        // basalt are the stone tile of the ocean's and the basalt wastes'
        // sheets, sea ice the wood tile of the frozen wastes' (its layered
        // glacial ice), and a mussel bed the shell code, the ocean sheet's
        // shell bed.
        Material::ReefRock | Material::Basalt => 5,
        Material::SeaIce => WOOD,
        Material::MusselBed => SHELL,
        // Grass and dry grass: the shader's own default green.
        _ => 2,
    }
}

/// The tilesets in the order `atlas.png` holds them, which is the sorted file
/// name. Both this and `tools/build_tileset_atlas.py` DERIVE the order from
/// the names rather than storing a manifest, so there is no third file to fall
/// out of step; `the_atlas_holds_the_tilesets_this_names` reads the real
/// directory and the real PNG and holds them together.
pub const TILESETS: [&str; 16] = [
    "asteroid",
    "basalt_wastes",
    "beach",
    "desert",
    "fields",
    "frozen_wastes",
    "jungle",
    "lunar_regolith",
    "mountains",
    "ocean",
    "redwood_forest",
    "sporewood",
    "swamp",
    "tundra",
    // Sequoia's and Solaria's own (`intro-cutscene` design 23y,
    // `tools/art/flora_sheets.py`): named to sort last, so no slot moves.
    "umber_grove",
    "verdigris_garden",
];

/// Where a tileset sits in `atlas.png`, by its name.
pub fn sheet_index(name: &str) -> u32 {
    TILESETS
        .iter()
        .position(|&t| t == name)
        .expect("a shipped tileset") as u32
}

/// Which tileset a biome is drawn from. Every sheet keeps the same layout -
/// (0,0) its own ground, (1,0) that ground fading into the earth under it,
/// (2,0) the earth, (3,0) the stone - so a biome is a slot and nothing else
/// about the drawing changes.
pub fn tileset_slot(biome: Biome) -> u32 {
    // Another world's sheets while the intro cutscene visits it (design 23t),
    // or while a build for it runs ahead (design 27).
    let over = match world_pin() {
        Some(pin) => pin.sheets[biome as usize],
        None => SHEETS_OVER[biome as usize].load(Ordering::Acquire),
    };
    if over != NO_SHEET {
        return over;
    }
    let name = match biome {
        Biome::Ocean => "ocean",
        Biome::Beach => "beach",
        Biome::Fields => "fields",
        Biome::Desert => "desert",
        Biome::Jungle => "jungle",
        Biome::Swamp => "swamp",
        Biome::Mountains => "mountains",
        Biome::Tundra => "tundra",
    };
    TILESETS
        .iter()
        .position(|&t| t == name)
        .expect("every biome names a shipped tileset") as u32
}

/// Whether another world's sheets are drawn (`set_biome_sheets`).
pub fn sheets_overridden() -> bool {
    SHEETS_OVER
        .iter()
        .any(|slot| slot.load(Ordering::Relaxed) != NO_SHEET)
}

/// No sheet set over a biome: its own.
const NO_SHEET: u32 = u32::MAX;

/// The sheet each biome draws from on the world being drawn, when it is not
/// Tenebris's (`intro-cutscene` design 23t): set with the generator.
static SHEETS_OVER: [AtomicU32; 8] = [const { AtomicU32::new(NO_SHEET) }; 8];

/// Draw each biome from the named sheet (`Biome` order), as another world's
/// ground does; `None` gives every biome its own back.
pub fn set_biome_sheets(sheets: Option<[&str; 8]>) {
    for (k, slot) in SHEETS_OVER.iter().enumerate() {
        slot.store(
            sheets.map_or(NO_SHEET, |names| sheet_index(names[k])),
            Ordering::Release,
        );
    }
}

/// Snow is a MATERIAL rather than a biome: it caps a field above the snow line
/// and a pole at any height, so its side cannot come from the cell's own sheet
/// or a snowy meadow would fade into summer grass. It takes the tundra sheet,
/// whose (1,0) is snow over earth - Tenebris's `dirt_snow`, authored.
pub fn snow_slot() -> u32 {
    tileset_slot(Biome::Tundra)
}

/// The nearest direction to `from` whose ground stands inside `band` metres
/// of altitude, searched on rings of the tangent plane out to three
/// kilometres.
///
/// The spawn stands seventy-four metres up, so its column tier holds nothing
/// below sea level at all: every question about water in a cave has to be
/// asked somewhere else, and this is how both the measuring test and the
/// capture harness get there. One implementation, so the picture and the
/// number are taken of the same ground.
pub fn nearest_ground_near(from: Vec3, band: std::ops::Range<f32>) -> Option<Vec3> {
    let from = from.normalize_or(Vec3::Y);
    let u = Vec3::Y.cross(from).normalize_or(Vec3::X);
    let v = from.cross(u);
    for ring in 1..=60 {
        let arc = ring as f32 * 50.0 / planet_radius();
        for step in 0..48 {
            let a = step as f32 / 48.0 * std::f32::consts::TAU;
            let direction =
                (from * arc.cos() + (u * a.cos() + v * a.sin()) * arc.sin()).normalize();
            if band.contains(&surface_height(direction)) {
                return Some(direction);
            }
        }
    }
    None
}

/// Water. Never a face - a water cell draws its seabed and the sheet draws
/// its surface - so it has no tile in the shader's table; what reads it is
/// the submerged term, asking a layer whether it is wet.
pub const WATER: u32 = 13;
/// Earth, on its own code at last. The two above it are faces rather than
/// materials - the picture a sod cell shows on its SIDE, which is that sod
/// fading into the earth under it - and nothing in a column is ever made of
/// them, so they are the shader's to derive and never a cell's material.
pub const DIRT: u32 = 10;
/// The side of a grass cell: `fields.png` tile (1,0), the shipped transition.
pub const GRASS_SIDE: u32 = 11;
/// The side of a snow cell: the same transition with its sod band taken to
/// snow, which is Tenebris's `dirt_snow` derived rather than authored. The
/// authored tile exists at (1,0) of `tundra.png` and `frozen_wastes.png` and
/// is out of reach until a body can bind its own tileset.
pub const SNOW_SIDE: u32 = 12;
/// Tilled soil (`farming-and-smelting` decision 2): the fields sheet's own
/// tilled-soil tile on top, earth on its sides, in whatever biome it lies.
pub const TILLED: u32 = 14;
/// A station block, the forge first (decision 8): the mountains sheet's slate
/// bricks. The LAST code the four-bit material word has: a later station
/// shares it or the word widens.
pub const FORGE: u32 = 15;
/// A ground face drawn from its sheet's (3,1) tile, the ocean sheet's shell
/// bed (`ocean-environments` B24): the mussel bed. Nine was never a cell's
/// code (the plants' leaf tile, a piece's), so a cell may take it.
pub const SHELL: u32 = 9;
/// Tree wood: the trunk's code in the surface pass (the sheet's (2,1),
/// "oak bark" on the fields sheet), which the workbench block shares.
pub const WOOD: u32 = 8;

fn material_index(direction: Vec3, height: f32, biome: Biome) -> u32 {
    // A town's lanes and floors are its own top (`cities-in-the-world`).
    let town = pbd_core::settlement::ground::top(terrain_config(), direction);
    let material =
        town.unwrap_or_else(|| planet_gen::top_material(terrain_config(), direction, height));
    // A river's bed is drawn as a bed (`flora-v2` 12.10): a grass or snow
    // top under its water as dirt, sand as the seabed's sand, so nothing
    // grows there. The generator's river, the answer the column tier's
    // `reconcile_surface` gives from the column's own water.
    // Not in a town's footprint, where the generator puts no river.
    if town.is_none()
        && matches!(
            material,
            Material::Grass
                | Material::DryGrass
                | Material::JungleGrass
                | Material::Snow
                | Material::Sand
        )
        && pbd_core::rivers::floods(terrain_config(), direction)
    {
        return bed_code(material.drowned());
    }
    match (material, biome) {
        // Beach sand below the waterline is the seabed, which the water pass
        // tints; a desert dune and a swamp sward are their own tiles.
        (Material::Sand, _) if height < terrain_config().sea_level_m => 0,
        (Material::Sand, Biome::Desert) => 4,
        (Material::Grass, Biome::Swamp) => 7,
        _ => render_code(material),
    }
}

#[cfg(test)]
mod bed_tests {
    use super::*;

    /// `flora-v2` 12.10: the river the owner stood in. Off the column tier
    /// the record of its bed is dirt and stands no tree; on the tier,
    /// reconciled from the column with the river's water over the meadow's
    /// top, the same; and the column itself still holds the meadow's grass.
    #[test]
    fn a_river_bed_record_is_dirt_and_grows_nothing() {
        let d = pbd_core::geo::direction(pbd_core::geo::LatLon {
            lat: 28.25_f32.to_radians(),
            lon: 0.75_f32.to_radians(),
        });
        let cfg = terrain_config();
        assert!(pbd_core::rivers::floods(cfg, d));
        let height = surface_height(d);
        let top = planet_gen::top_material(cfg, d, height);
        assert!(
            matches!(
                top,
                Material::Grass | Material::DryGrass | Material::JungleGrass
            ),
            "the generator's top is the meadow's: {top:?}"
        );
        let word = surface_code(d, height);
        assert_eq!(word & 0xff, DIRT, "the far record draws the bed as dirt");
        let grows =
            |word: u32| (0..20_000u32).any(|id| pbd_core::flora::grows_tree(&cfg.trees, id, word));
        assert!(!grows(word), "no tree on a river's bed");
        // The meadow beside it, with the same biome byte, does grow them.
        assert!(grows(word & !0xff | render_code(top)));
        // On the tier: the column with the river over the bed.
        let column = pbd_core::column::generate_solid(cfg, d);
        let surface = column.surface().unwrap();
        assert_eq!(column.material(surface), top, "the column keeps its grass");
        let mut finest = vec![<crate::planet::GpuCell as bytemuck::Zeroable>::zeroed()];
        finest[0].metadata[1] = word & !0xff | render_code(top);
        crate::planet::column::reconcile_surface(&mut finest, &[], 0, &column);
        assert_eq!(finest[0].metadata[1] & 0xff, DIRT);
        assert!(!grows(finest[0].metadata[1]));
    }
}

#[cfg(test)]
mod tests {
    /// MEASUREMENT (the PR #176 playtest): the ground the coast spawn read
    /// at the direction it chose, against the 42.6 m the walker stood on.
    #[test]
    #[ignore]
    fn measure_coast_spawn_ground() {
        let d = bevy::math::Vec3::new(4041.1, 2332.7, 1293.0).normalize();
        println!(
            "MEASURE generator {} r {} surface {} natural {}",
            super::generator_version(),
            super::planet_radius(),
            super::surface_height(d),
            pbd_core::column::natural_surface_m(super::terrain_config(), d)
        );
    }

    /// Every carried version answers its own config, a version this build
    /// lacks is refused, and switching to the version already chosen changes
    /// nothing (`bigger-biomes` decision 8). Switching to ANOTHER version is
    /// `tests/generator_switch.rs`, in a process of its own, since the choice
    /// is global and every test here reads it.
    #[test]
    fn the_generator_switches_only_to_versions_this_build_carries() {
        use pbd_core::terrain::GENERATOR_VERSION;
        assert_eq!(super::generator_version(), GENERATOR_VERSION);
        let epoch = super::terrain_epoch();
        assert_eq!(super::switch_generator(GENERATOR_VERSION), Ok(false));
        assert_eq!(super::terrain_epoch(), epoch, "no switch, no new epoch");
        assert_eq!(
            super::terrain_config(),
            &super::TerrainConfig::for_version(GENERATOR_VERSION).unwrap()
        );
        for version in 4..=GENERATOR_VERSION {
            assert_eq!(
                super::carried(version),
                super::TerrainConfig::for_version(version).as_ref()
            );
        }
        let missing = super::switch_generator(99).expect_err("not carried");
        assert!(missing.contains("version 99"), "{missing}");
        assert_eq!(super::generator_version(), GENERATOR_VERSION);
    }

    /// The three face codes are written here AND in `planet_surface.wgsl`,
    /// which is two copies of one fact. So this reads the REAL shader and
    /// holds it to these: a code that drifts is a wall drawn as something
    /// else, and nothing else in the build would notice.
    #[test]
    fn the_shader_agrees_about_the_face_codes() {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        for (name, code) in [
            ("DIRT_CODE", super::DIRT),
            ("GRASS_SIDE_CODE", super::GRASS_SIDE),
            ("SNOW_SIDE_CODE", super::SNOW_SIDE),
        ] {
            let line = format!("const {name} = {code}u;");
            assert!(
                shader.contains(&line),
                "planet_surface.wgsl should declare `{line}`"
            );
        }
    }

    /// The column's span is written three times: `column::BASE_M` and
    /// `LAYERS` in pbd-core, `COLUMN_BASE_M` and `COLUMN_TOP_M` in
    /// `planet_surface.wgsl`, and `COLUMN_BASE_M` again in
    /// `planet_visibility.wgsl`. Both shaders say a test holds them together;
    /// until `taller-mountains` (decision 7) none did. This reads the real
    /// files, so a tier that grows in one place and not the others fails
    /// here rather than drawing a flattened summit.
    #[test]
    fn the_shaders_carry_the_column_span() {
        use pbd_core::column;
        let base = format!("const COLUMN_BASE_M: f32 = {:.1};", column::BASE_M as f32);
        let top = format!(
            "const COLUMN_TOP_M: f32 = {:.1};",
            (column::BASE_M + column::LAYERS as i32) as f32
        );
        let surface = include_str!("../../../assets/shaders/planet_surface.wgsl");
        let visibility = include_str!("../../../assets/shaders/planet_visibility.wgsl");
        assert!(
            surface.contains(&base),
            "planet_surface.wgsl lacks `{base}`"
        );
        assert!(surface.contains(&top), "planet_surface.wgsl lacks `{top}`");
        assert!(
            visibility.contains(&base),
            "planet_visibility.wgsl lacks `{base}`"
        );
    }

    /// The voxel light rule is written TWICE: in `pbd_core::light`, where it
    /// is tested, and in `planet_surface.wgsl`, where it actually runs -
    /// because every vertex in this renderer is generated in the shader, so
    /// there is no CPU mesh to bake a corner into. Two copies of one fact
    /// drift, so this reads the REAL shader and holds it to the core's
    /// numbers.
    ///
    /// What it proves is narrow and worth saying: that the CONSTANTS agree. It
    /// cannot prove the shader's arithmetic, and the captures are what check
    /// that. A ladder quietly changed in one file lights every crease in the
    /// world differently and nothing else in the build says a word.
    #[test]
    fn the_shader_carries_the_reference_light_constants() {
        use pbd_core::light;
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        for line in [
            format!("const LIGHT_MAX: f32 = {:.1};", light::MAX as f32),
            format!("const CONTACT_1: f32 = {:.2};", light::CONTACT[1]),
            format!("const CONTACT_2: f32 = {:.2};", light::CONTACT[2]),
            format!("const CONTACT_3: f32 = {:.2};", light::CONTACT[3]),
            format!("const LIGHT_LAYERS: u32 = {}u;", pbd_core::column::LAYERS),
            format!(
                "const LIGHT_WORDS: u32 = {}u;",
                crate::planet::column::LIGHT_WORDS
            ),
            format!(
                "const MATERIAL_WORDS: u32 = {}u;",
                crate::planet::column::MATERIAL_WORDS
            ),
            format!(
                "const MATERIAL_PER_WORD: u32 = {}u;",
                crate::planet::column::MATERIAL_PER_WORD
            ),
            format!(
                "const PLACED_SHEETS_BASE: u32 = {}u;",
                crate::planet::column::PLACED_SHEETS_BASE
            ),
            format!("const PLACED_SHEET_SHIFT: u32 = {PLACED_SHEET_SHIFT}u;"),
            format!("const ORE_SHEET: u32 = {ORE_SHEET}u;"),
            format!(
                "const PLACED_SHEET_MASK: u32 = {:#010x}u;",
                0xf << PLACED_SHEET_SHIFT
            ),
            format!(
                "const COLUMN_WATER_SHIFT: u32 = {}u;",
                crate::planet::column::WATER_SHIFT
            ),
            format!(
                "const TORCH_SHIFT: u32 = {}u;",
                crate::planet::column::TORCH_SHIFT
            ),
            format!(
                "const LAMP_LAYER_MASK: u32 = {:#x}u;",
                crate::planet::column::LAMP_LAYER_MASK
            ),
            format!(
                "const LAMP_KIND_SHIFT: u32 = {}u;",
                crate::planet::column::LAMP_KIND_SHIFT
            ),
            format!(
                "const LAMP_LIT_BIT: u32 = {:#010x}u;",
                crate::planet::column::LAMP_LIT_BIT
            ),
            format!(
                "const COLUMN_WATER_MASK: u32 = {:#x}u;",
                crate::planet::column::WATER_MASK
            ),
            format!(
                "const COLUMN_WATER_SHORT_SHIFT: u32 = {}u;",
                crate::planet::column::WATER_SHORT_SHIFT
            ),
            format!(
                "const COLUMN_WATER_SHORT_MASK: u32 = {:#x}u;",
                crate::planet::column::WATER_SHORT_MASK
            ),
            format!(
                "const TORCH_TINT: vec3<f32> = vec3<f32>({:.2}, {:.2}, {:.2});",
                light::TORCH_TINT[0],
                light::TORCH_TINT[1],
                light::TORCH_TINT[2]
            ),
            format!("const TORCH_GAIN: f32 = {:.2};", light::TORCH_GAIN),
            format!("const AMBIENT_FLOOR: f32 = {:.2};", light::AMBIENT_FLOOR),
            format!("    var night = {:.2};", light::NIGHT_FILL),
            // The day's edge, which `Clock::daylight` writes out in Rust.
            "let daylight = smoothstep(-0.13,0.20,sun_elevation);".to_string(),
            // The lamp curve, written out the same way on both sides.
            "    let g = f * (2.0 - f);\n    return g * g;".to_string(),
            // Decision 15 (survey L4): the lamp fades where the sun reaches,
            // the core's `light::lamp_share` written out.
            "    return 1.0 - clamp(daylight, 0.0, 1.0) * clamp(sky, 0.0, 1.0);".to_string(),
            // ... laid over the albedo by the sky's reach at the fragment.
            "*lamp_share(skylight, daylight);".to_string(),
            format!(
                "const GLOW_LIT_BIT: u32 = {:#010x}u;",
                crate::planet::column::GLOW_LIT_BIT
            ),
            format!(
                "const GLOW_FLOWER_BIT: u32 = {}u;",
                crate::planet::column::GLOW_FLOWER_BIT
            ),
            // `glowing-mushrooms` design 4: a picked cell draws no flower.
            format!(
                "const GLOW_PICKED_BIT: u32 = {}u;",
                crate::planet::column::GLOW_PICKED_BIT
            ),
            "if green && !picked && (glowing || roll(id,SALT_FLOWER) < params.clutter_chance.y) {"
                .to_string(),
            // The cap's night colour is the core's, which the body glow takes.
            {
                let [r, g, b] = pbd_core::flora::GLOW_HEAD_RGB;
                format!("const GLOW_HEAD_RGB: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});")
            },
            // The shader's `grassy`, which is where it grows flowers, is the
            // list the bake lights a glowing flower's ground by.
            format!(
                "fn grassy(material: u32) -> bool {{ return {}; }}",
                crate::planet::column::GRASSY_CODES
                    .iter()
                    .map(|code| format!("material=={code}u"))
                    .collect::<Vec<_>>()
                    .join(" || ")
            ),
        ] {
            assert!(
                shader.contains(&line),
                "planet_surface.wgsl should declare `{line}`"
            );
        }
        // Which lamp a record's kind names: the shader's numbers are the
        // core's order, so a candle is drawn as a candle.
        use pbd_core::terrain::Material;
        for (name, lamp) in [
            ("LAMP_TORCH", Material::Torch),
            ("LAMP_POST", Material::LanternPost),
            ("LAMP_WALL", Material::LanternWall),
            ("LAMP_HANGING", Material::LanternHanging),
            ("LAMP_BRAZIER", Material::Brazier),
            ("LAMP_CANDLE", Material::Candle),
            ("LAMP_CAMPFIRE", Material::Campfire),
            ("LAMP_ELECTRIC", Material::ElectricLamp),
        ] {
            let index = Material::LAMPS.iter().position(|&m| m == lamp).unwrap();
            let line = format!("const {name}: u32 = {index}u;");
            assert!(
                shader.contains(&line),
                "planet_surface.wgsl should declare `{line}`"
            );
        }
        // The step is one, and the shader relies on it: `corner_light` steps
        // up exactly one layer where it finds no air, and `sky_at` divides by
        // LIGHT_MAX with nothing else in the way.
        assert_eq!(
            light::STEP,
            1,
            "a step of anything else needs the shader to know"
        );
    }

    /// The shader's tile table, `if code==Nu { ... tile=vec2(x.,y.); }`, read
    /// off the shipped file: which tile of a sheet each material code draws.
    fn shader_tiles() -> Vec<(u32, (u32, u32))> {
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        shader
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                let code = line
                    .strip_prefix("if code==")?
                    .split('u')
                    .next()?
                    .parse()
                    .ok()?;
                let tile = line.split("tile=vec2(").nth(1)?.split(')').next()?;
                let mut parts = tile.split(',').map(|p| p.trim().trim_end_matches('.'));
                Some((
                    code,
                    (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?),
                ))
            })
            .collect()
    }

    /// A sheet's sixteen tile names, from `biomes.json`, in the row-major order
    /// the atlas holds them. A hand parse rather than a JSON crate: one array
    /// of strings under one id is not worth a dependency.
    fn sheet_tile_names(id: &str) -> Vec<String> {
        let json = include_str!("../../../assets/tilesets/biomes.json");
        let start = json
            .find(&format!("\"id\": \"{id}\""))
            .unwrap_or_else(|| panic!("biomes.json names the {id} sheet"));
        let tiles = &json[start..];
        let tiles = &tiles[tiles.find("\"tiles\"").expect("a tiles array")..];
        let open = tiles.find('[').expect("an array");
        let close = tiles.find(']').expect("a closed array");
        tiles[open + 1..close]
            .split(',')
            .map(|name| name.trim().trim_matches('"').to_owned())
            .collect()
    }

    /// Every material is drawn on a tile whose name in its sheet's own manifest
    /// says what it is. This is `tools/block_audit.py`'s text output as an
    /// assertion, and it is what would have caught the snow cap drawing the
    /// tundra sheet's "cold granite" and every sand cap its sheet's "packed
    /// path" - the tiles had only ever lent their brightness to a flat colour,
    /// and the day caps drew real colours they showed what they pointed at.
    #[test]
    fn the_shader_draws_each_material_on_a_tile_named_for_it() {
        let tiles = shader_tiles();
        let tile_of = |code: u32| {
            tiles
                .iter()
                .find(|(c, _)| *c == code)
                .map(|(_, tile)| *tile)
                .unwrap_or((0, 0))
        };
        let index = |(x, y): (u32, u32)| (y * 4 + x) as usize;
        for (code, sheet, word) in [
            (6, "tundra", "snow"),
            (0, "ocean", "sand"),
            (1, "beach", "sand"),
            (4, "desert", "sand"),
            (TILLED, "fields", "tilled"),
            (FORGE, "mountains", "bricks"),
        ] {
            let names = sheet_tile_names(sheet);
            let name = &names[index(tile_of(code))];
            assert!(
                name.contains(word),
                "code {code} draws {sheet}'s tile #{} \"{name}\", which is not {word}",
                index(tile_of(code))
            );
        }
        // Water draws NO face and so has no tile: a water cell shows its
        // seabed, and the sheet shows its surface. What reads its code is the
        // submerged term, asking a layer whether it is wet.
        assert!(
            !tiles.iter().any(|(code, _)| *code == WATER),
            "water has a tile in the shader, so something draws a face of it"
        );
        assert_ne!(
            render_code(Material::Water),
            render_code(Material::Air),
            "a face cannot tell water from air if they share a code"
        );
        // Stone is every sheet's #3 and the sward every sheet's #0.
        assert_eq!(index(tile_of(5)), 3, "stone is the sheet's stone");
        assert_eq!(index(tile_of(2)), 0, "grass is the sheet's ground");
        assert_eq!(&sheet_tile_names("fields")[3], "limestone");
        assert_eq!(&sheet_tile_names("fields")[0], "pasture grass");
        // Tilled soil and the forge are drawn from one sheet each, named
        // by the biome's place in `Biome`, wherever they lie.
        let shader = include_str!("../../../assets/shaders/planet_surface.wgsl");
        use pbd_core::planet_gen::Biome;
        for line in [
            format!("const TILLED_CODE = {TILLED}u;"),
            format!("const FORGE_CODE = {FORGE}u;"),
            format!("const FIELDS_BIOME = {}u;", Biome::Fields as u32),
            format!("const MOUNTAINS_BIOME = {}u;", Biome::Mountains as u32),
            // The swamp's reeds (`swamps` decision 5).
            format!("const SWAMP_BIOME = {}u;", Biome::Swamp as u32),
        ] {
            assert!(shader.contains(&line), "the shader should declare `{line}`");
        }
        assert_eq!(render_code(Material::Tilled), TILLED);
        assert_eq!(render_code(Material::Forge), FORGE);
        assert_eq!(render_code(Material::Workbench), WOOD);
        assert_eq!(render_code(Material::Chest), WOOD);
        assert_eq!(index(tile_of(WOOD)), 6, "the workbench is the trunk's wood");
        assert!(sheet_tile_names("fields")[6].contains("bark"));
        // The sea's cells (`ocean-environments` B24): each an existing code
        // on a sheet of its own, on the tile named for it.
        assert!(shader.contains(&format!("const SHELL_CODE = {SHELL}u;")));
        assert!(shader.contains("tile=vec2(3.,1.)"), "the shell bed's tile");
        for (material, sheet, at, word) in [
            (Material::ReefRock, "ocean", tile_of(5), "reef limestone"),
            (Material::Basalt, "basalt_wastes", tile_of(5), "basalt"),
            (
                Material::SeaIce,
                "frozen_wastes",
                tile_of(WOOD),
                "glacial ice",
            ),
            (Material::MusselBed, "ocean", (3, 1), "shell bed"),
        ] {
            assert_eq!(pbd_core::column::own_sheet(material), Some(sheet));
            let name = &sheet_tile_names(sheet)[index(at)];
            assert!(name.contains(word), "{material:?} draws \"{name}\"");
        }
        assert_eq!(render_code(Material::MusselBed), SHELL);
    }

    /// The atlas is baked by `tools/build_tileset_atlas.py`, which derives its
    /// slot order by sorting the tileset file names. This names the same order
    /// and would be a silent lie if a tileset were added, so it reads the real
    /// directory and the real PNG's header.
    #[test]
    fn the_atlas_holds_the_tilesets_this_names() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tilesets");
        let mut found: Vec<String> = std::fs::read_dir(&dir)
            .expect("the tilesets ship with the repository")
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let stem = path.file_stem()?.to_str()?.to_owned();
                (path.extension()? == "png" && stem != "atlas").then_some(stem)
            })
            .collect();
        found.sort();
        assert_eq!(found, super::TILESETS, "the slot order is the sorted name");

        let atlas = std::fs::read(dir.join("atlas.png")).expect("the atlas is committed");
        let width = u32::from_be_bytes(atlas[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(atlas[20..24].try_into().unwrap());
        // Four sheets across and down, four tiles each, 32 texels a tile:
        // the grid `pixel_tile` indexes.
        assert_eq!(
            (width, height),
            (512, 512),
            "atlas.png is 4x4 sheets of 4x4 tiles"
        );
    }

    /// `flora-v2` design 9.1, 9.2: the tuft ramps and the plants' tile means
    /// in `pbd_core::flora` are read off the committed atlas, by the mockup's
    /// own rules (`foliage.html`, `groundRamp` and the mean linear colour).
    /// The atlas is the one source; on a difference this prints the table to
    /// paste, so a repainted tile moves the tufts with it.
    #[test]
    fn the_plants_colours_are_the_atlas_s() {
        use pbd_core::flora::{PLANT_MEANS, TUFT_RAMPS};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tilesets/atlas.png");
        let atlas = image::open(path).expect("the atlas decodes").to_rgb8();
        let tile = |slot: u32, tx: u32, ty: u32| -> Vec<[u8; 3]> {
            let (x0, y0) = ((slot % 4) * 128 + tx * 32, (slot / 4) * 128 + ty * 32);
            (0..32)
                .flat_map(|y| (0..32).map(move |x| (x, y)))
                .map(|(x, y)| atlas.get_pixel(x0 + x, y0 + y).0)
                .collect()
        };
        let pack = |c: [u8; 3]| (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
        // `groundRamp`: sorted by Rec. 709 luminance (stable), cut in thirds,
        // each third's commonest colour, the first to reach the top count.
        let ramp = |texels: Vec<[u8; 3]>| -> [u32; 3] {
            let luma =
                |c: &[u8; 3]| 0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64;
            let mut sorted = texels;
            sorted.sort_by(|a, b| luma(a).total_cmp(&luma(b)));
            let n = sorted.len();
            std::array::from_fn(|k| {
                let part = &sorted[n * k / 3..n * (k + 1) / 3];
                let mut count = std::collections::HashMap::new();
                let (mut best, mut top) = (part[0], 0);
                for c in part {
                    let seen = count.entry(*c).or_insert(0);
                    *seen += 1;
                    if *seen > top {
                        top = *seen;
                        best = *c;
                    }
                }
                pack(best)
            })
        };
        // The mean LINEAR colour, written through the shader's `pow(1/2.2)`.
        let mean = |texels: Vec<[u8; 3]>| -> u32 {
            let lin = |v: u8| {
                let v = v as f64 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            let n = texels.len() as f64;
            let m: [u8; 3] = std::array::from_fn(|i| {
                let sum: f64 = texels.iter().map(|c| lin(c[i])).sum();
                (255.0 * (sum / n).powf(1.0 / 2.2)).round() as u8
            });
            pack(m)
        };
        let mut ramps = [[0; 3]; 8];
        let mut means = [[0; 3]; 8];
        let biomes = [
            Biome::Ocean,
            Biome::Beach,
            Biome::Fields,
            Biome::Desert,
            Biome::Jungle,
            Biome::Swamp,
            Biome::Mountains,
            Biome::Tundra,
        ];
        for (i, biome) in biomes.into_iter().enumerate() {
            assert_eq!(biome as usize, i, "the tables are in `Biome` order");
            let slot = tileset_slot(biome);
            // The mountains' tufts stand on the alpine turf (3,2)
            // (`mountain-ground` design 9), not its scree.
            ramps[i] = if biome == Biome::Mountains {
                ramp(tile(slot, 3, 2))
            } else {
                ramp(tile(slot, 0, 0))
            };
            means[i] = [
                mean(tile(slot, 0, 2)),
                mean(tile(slot, 2, 1)),
                mean(tile(slot, 3, 0)),
            ];
        }
        assert_eq!(
            ramps, TUFT_RAMPS,
            "TUFT_RAMPS should be {ramps:#08x?}, off the atlas"
        );
        assert_eq!(
            means, PLANT_MEANS,
            "PLANT_MEANS should be {means:#08x?}, off the atlas"
        );
        // Each visited world's roster (`intro-cutscene` 23y) holds the same
        // colours off its own sheets, named in `world_looks.ron`.
        #[derive(serde::Deserialize)]
        struct Look {
            generator: u32,
            sheets: [String; 8],
        }
        #[derive(serde::Deserialize)]
        struct Looks {
            worlds: Vec<Look>,
        }
        let looks: Looks = ron::from_str(include_str!("../../../assets/config/world_looks.ron"))
            .expect("world_looks.ron");
        let mut checked = 0;
        for look in looks.worlds {
            let Some(cfg) = pbd_core::planet_gen::TerrainConfig::for_generator(look.generator)
            else {
                continue;
            };
            let roster = cfg.flora.roster();
            if cfg.flora == pbd_core::flora_kit::FloraKit::Tenebris
                || cfg.flora == pbd_core::flora_kit::FloraKit::Barren
            {
                continue;
            }
            let mut ramps = [[0; 3]; 8];
            let mut means = [[0; 3]; 8];
            for (i, name) in look.sheets.iter().enumerate() {
                let slot = sheet_index(name);
                ramps[i] = if i == Biome::Mountains as usize {
                    ramp(tile(slot, 3, 2))
                } else {
                    ramp(tile(slot, 0, 0))
                };
                means[i] = [
                    mean(tile(slot, 0, 2)),
                    mean(tile(slot, 2, 1)),
                    mean(tile(slot, 3, 0)),
                ];
            }
            assert_eq!(
                ramps, roster.tuft_ramps,
                "generator {}'s tuft ramps should be {ramps:#08x?}",
                look.generator
            );
            assert_eq!(
                means, roster.plant_means,
                "generator {}'s plant means should be {means:#08x?}",
                look.generator
            );
            checked += 1;
        }
        assert_eq!(checked, 2, "Sequoia's and Solaria's rosters");
    }

    /// `mountain-ground` design 10, 11: a Mountains cell's record carries
    /// its relief, scree at a cliff's foot and a flat, decided from its
    /// neighbours at the draw, on every world (version 14's as well as 15's);
    /// its material code is its top's, so a dig takes the cell's own block.
    #[test]
    fn mountain_relief_is_drawn_and_moves_no_cell() {
        use pbd_core::flora::{FLAT_BIT, SCREE_BIT};
        let cfg = terrain_config();
        let golden = std::f32::consts::PI * (3. - 5_f32.sqrt());
        let (mut scree, mut flat) = (0, 0);
        for i in 0..400_000 {
            let y = 1. - 2. * (i as f32 + 0.5) / 400_000.;
            let r = (1. - y * y).sqrt();
            let d = Vec3::new(
                r * (golden * i as f32).cos(),
                y,
                r * (golden * i as f32).sin(),
            )
            .normalize();
            let height = surface_height(d);
            if planet_gen::biome_at(cfg, d, height) != Biome::Mountains
                || pbd_core::settlement::ground::top(cfg, d).is_some()
            {
                continue;
            }
            let word = surface_code(d, height);
            let relief = pbd_core::mountain::relief(cfg, d, height);
            assert_eq!((word >> SCREE_BIT) & 1 == 1, relief.scree, "{d}");
            assert_eq!((word >> FLAT_BIT) & 1 == 1, relief.flat, "{d}");
            // The same relief on a version 14 world: a draw-time look.
            let v14 = TerrainConfig::TENEBRIS_V14;
            assert_eq!(
                pbd_core::mountain::draw_relief(&v14, d, height, Biome::Mountains),
                relief
            );
            // The relief rides bits of its own: the code byte is the top's,
            // as the column holds it.
            let top = planet_gen::top_material(cfg, d, height.floor());
            assert_eq!(
                word & 0xff,
                material_index(d.normalize_or(Vec3::Y), height, Biome::Mountains),
                "{d}: the record is its top"
            );
            if relief.scree && top == Material::Stone {
                scree += 1;
            }
            if relief.flat {
                flat += 1;
            }
        }
        assert!(scree > 0 && flat > 0, "{scree} scree, {flat} flat");
    }

    /// `sand-tiles`: the beach's sand tiles the game samples hold no blue or
    /// teal texel, and the desert's top is another sand: its mean linear red
    /// over blue at least twice the beach top's.
    #[test]
    fn beach_sand_and_desert_sand_are_drawn_apart() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tilesets/atlas.png");
        let atlas = image::open(path).expect("the atlas decodes").to_rgb8();
        let tile = |biome: Biome, tx: u32| -> Vec<[u8; 3]> {
            let slot = tileset_slot(biome);
            let (x0, y0) = ((slot % 4) * 128 + tx * 32, (slot / 4) * 128);
            (0..32)
                .flat_map(|y| (0..32).map(move |x| (x, y)))
                .map(|(x, y)| atlas.get_pixel(x0 + x, y0 + y).0)
                .collect()
        };
        for tx in 0..3 {
            for c in tile(Biome::Beach, tx) {
                assert!(
                    c[2] <= c[0] && c[1] <= c[0],
                    "beach ({tx},0) has a blue or teal texel {c:?}"
                );
            }
        }
        let red_over_blue = |texels: Vec<[u8; 3]>| {
            let lin = |v: u8| ((v as f64 / 255.0 + 0.055) / 1.055).powf(2.4);
            let r: f64 = texels.iter().map(|c| lin(c[0])).sum();
            let b: f64 = texels.iter().map(|c| lin(c[2])).sum();
            r / b
        };
        let beach = red_over_blue(tile(Biome::Beach, 0));
        let desert = red_over_blue(tile(Biome::Desert, 0));
        assert!(
            desert >= 2.0 * beach,
            "desert red/blue {desert:.2} against the beach's {beach:.2}"
        );
    }

    use super::*;
    #[test]
    fn clearance_is_finite_quantized_and_covers_land_and_ocean() {
        let mut land = 0;
        let mut ocean = 0;
        for cell in super::super::topology::dual_sphere(3) {
            let h = surface_height(cell.direction);
            assert!(h.is_finite());
            assert_eq!(h % ELEVATION_STEP, 0.);
            assert_eq!(terrain_radius(cell.direction), planet_radius() + h.max(0.));
            assert_eq!(h, surface_height(cell.direction));
            if h < 0. {
                ocean += 1;
            } else {
                land += 1;
            }
        }
        assert!(
            land > 100 && ocean > 100,
            "a world needs substantial oceans and continents"
        );
        assert!(surface_height(Vec3::ZERO).is_finite());
    }

    /// Every version's summit stands under the cloud base
    /// (`taller-mountains` decision 6). Ground above it breaks what was
    /// written for ground below the cloud: rain shafts, the lightning bolt's
    /// direction, the rain volume round an eye above the base, and the map's
    /// overlay. Measured on each carried version's own ground, as its
    /// columns floor it, with the top cell's metre on it.
    #[test]
    fn the_summit_stands_under_the_cloud_base() {
        let base = crate::sky::cloud_radius() - planet_radius();
        let samples = 300_000;
        let golden = std::f32::consts::PI * (3. - 5_f32.sqrt());
        for version in 4..=pbd_core::terrain::GENERATOR_VERSION {
            // A number never shipped (13, `ocean-environments` B24) has none.
            let Some(cfg) = TerrainConfig::for_version(version) else {
                continue;
            };
            let peak = (0..samples)
                .map(|i| {
                    let y = 1. - 2. * (i as f32 + 0.5) / samples as f32;
                    let r = (1. - y * y).max(0.).sqrt();
                    let a = golden * i as f32;
                    pbd_core::column::surface_m(&cfg, Vec3::new(r * a.cos(), y, r * a.sin()))
                })
                .fold(f32::MIN, f32::max);
            assert!(
                peak + 1.0 < base,
                "version {version}'s summit {peak} m reaches the cloud base at {base} m"
            );
        }
    }

    /// The relief is authored for a walker: summits about 290 m (version 6,
    /// survey H1) in ranges wide enough to walk up, rather than the +432 m
    /// cliffs the 4,000 m preview carried. The sea keeps more of its
    /// range than the land, because a shelf a walker cannot submerge in is
    /// not a sea. Measured over a Fibonacci sample of the sphere so no seam
    /// or pole is favoured.
    /// The walker's eye above its feet, which is the depth that decides
    /// whether walking out to sea ever becomes swimming.
    const EYE_PLUS_FEET: f32 = 2.5;

    /// How deep the sea is a hundred metres out from the shoreline the capture
    /// presets walk, which is well inside what a standing player can see.
    fn shore_profile() -> (f32, f32) {
        let lat = 72_f32.to_radians();
        let at = |lon: f32| Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin());
        let step = 2.833 / planet_radius();
        let mut lon = 0.0_f32;
        while surface_height(at(lon)) < 0.0 && lon < std::f32::consts::TAU {
            lon += step;
        }
        while surface_height(at(lon)) >= 0.0 && lon < 2.0 * std::f32::consts::TAU {
            lon += step;
        }
        // The deepest water within sight of the shore, rather than the depth
        // at one fixed distance: a coastline with real structure has inlets
        // and islands, so a single probe 100 m out can land back on dry
        // ground. What the swim needs is that water deep enough to submerge
        // in is reachable from the beach, which is what this measures.
        let mut deepest = (0.0_f32, 0.0_f32);
        let mut out = 0.0_f32;
        while out < 400.0 {
            out += 2.833;
            let depth = -surface_height(at(lon + out / planet_radius()));
            if depth > deepest.1 {
                deepest = (out, depth);
            }
        }
        deepest
    }

    /// What a capture preset is actually standing in, which is what decides
    /// how dense its trees are: the density table is per biome, so a frame
    /// that reads as closed canopy is a frame in a jungle rather than a
    /// scatter rule gone wrong. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn biome_under_each_capture_preset() {
        for (name, direction) in [
            ("surface", Vec3::new(0.8776, 0.4794, 0.0)),
            ("coast", Vec3::new(0.8776, 0.4794, 0.0)),
            (
                "spawn",
                crate::flight_view::FlightViewConfig::default().spawn_direction,
            ),
        ] {
            let d = direction.normalize();
            let h = surface_height(d);
            let code = surface_code(d, h);
            println!(
                "{name:8} height {h:6.1} m  material {}  biome {:?}",
                code & 0xff,
                planet_gen::biome_at(terrain_config(), d, h)
            );
        }
    }

    /// The generator is authored for THIS body: its land-scale fields derive
    /// their frequency from the radius it carries, so a config authored for a
    /// different one would put its hills at the wrong size. Two places hold
    /// the radius, so a test holds them together.
    #[test]
    fn the_generator_is_authored_for_this_bodys_radius() {
        assert_eq!(terrain_config().radius_m, planet_radius());
    }

    #[test]
    fn relief_is_cut_to_climbable_summits_over_a_sea_deep_enough_to_swim_in() {
        let samples = 200_000;
        let golden = std::f32::consts::PI * (3. - 5_f32.sqrt());
        let (mut peak, mut floor) = (f32::MIN, f32::MAX);
        for i in 0..samples {
            let y = 1. - 2. * (i as f32 + 0.5) / samples as f32;
            let r = (1. - y * y).max(0.).sqrt();
            let a = golden * i as f32;
            let h = surface_height(Vec3::new(r * a.cos(), y, r * a.sin()));
            peak = peak.max(h);
            floor = floor.min(h);
        }
        // The band the owner chose (survey H1, "about 290 m"), under the
        // cloud base (`the_summit_stands_under_the_cloud_base`).
        assert!((250.0..=295.0).contains(&peak), "summit {peak} m");
        // A shelf a walker cannot submerge in is not a sea: the water within
        // sight of a standing player has to be deeper than their eye.
        let shelf = shore_profile();
        assert!(
            shelf.1 > EYE_PLUS_FEET,
            "the sea is {:.1} m deep {:.0} m out, which a walker wades rather than swims",
            shelf.1,
            shelf.0
        );
        // The floor band widened from -110 when the land bias landed. The bias
        // shifts the whole continent field down to break the supercontinent, so
        // the deepest basin goes down with it: measured -126 m against -110
        // before. That is the choice's own consequence rather than a drift, and
        // what this assertion is for is unchanged - a sea a walker can swim in
        // and a floor that is not absurd under a 150 m summit.
        assert!((-145.0..=-60.0).contains(&floor), "ocean floor {floor} m");
    }
}

#[cfg(test)]
mod landmass_report {
    use super::*;

    /// Group the land into connected masses on a level-`n` dual sphere, largest
    /// first, as a share of all land. Shared by the pinning test and the two
    /// reports so there is one flood fill rather than three.
    fn land_masses(level: u32) -> (f32, Vec<f32>) {
        let cells = super::super::topology::dual_sphere(level);
        let sea = terrain_config().sea_level_m;
        let land: Vec<bool> = cells
            .iter()
            .map(|c| surface_height(c.direction) >= sea)
            .collect();
        let mut seen = vec![false; cells.len()];
        let mut sizes = Vec::new();
        for start in 0..cells.len() {
            if !land[start] || seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut size = 0usize;
            while let Some(index) = stack.pop() {
                size += 1;
                for &next in &cells[index].neighbors {
                    if land[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
            sizes.push(size);
        }
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        let land_total: usize = sizes.iter().sum();
        let shares = sizes
            .iter()
            .map(|s| *s as f32 / land_total.max(1) as f32)
            .collect();
        (land_total as f32 / cells.len() as f32, shares)
    }

    /// The land is several continents and a tail of islands, not one mass.
    ///
    /// Both halves are pinned because both causes are real: the continent
    /// frequency cuts the field, and the land FRACTION decides whether the
    /// pieces touch. Above about 45% land the sphere percolates and joins up
    /// however finely it is cut - measured, at `continent_scale` 2.4 with no
    /// land bias the largest mass is still 90.8% of the land. So a later
    /// tuning that raises the land back over the band restores the
    /// supercontinent without touching the frequency at all, and this fails.
    #[test]
    fn the_land_is_several_continents_and_a_tail_of_islands() {
        let (land, shares) = land_masses(5);
        assert!(
            (0.30..0.45).contains(&land),
            "land fraction {land:.3} is outside the band that keeps the masses apart"
        );
        assert!(
            shares[0] < 0.55,
            "the largest mass holds {:.1}% of the land: that is a supercontinent",
            100.0 * shares[0]
        );
        // Several masses worth calling continents, rather than one and gravel.
        let continents = shares.iter().filter(|s| **s > 0.05).count();
        assert!(
            (3..=8).contains(&continents),
            "{continents} masses hold more than a twentieth of the land"
        );
        // And a real tail behind them: islands, not just two or three lumps.
        let islands = shares.iter().filter(|s| **s < 0.01).count();
        assert!(islands >= 10, "only {islands} islands");
    }

    /// Sweep the continent field and report what each setting makes, so the
    /// candidates worth rendering are chosen off numbers rather than guesses.
    #[test]
    #[ignore = "a report: cargo test -p pbd-app --lib continent_sweep -- --ignored --nocapture"]
    fn continent_sweep() {
        let cells = super::super::topology::dual_sphere(6);
        println!("scale  bias  land%  masses  biggest%  top5 share of land");
        for scale in [0.8f32, 1.6, 2.4, 3.2, 4.0, 5.0] {
            for bias in [0.0f32, -0.05, -0.10] {
                let cfg = TerrainConfig {
                    continent_scale: scale,
                    land_bias: bias,
                    ..*terrain_config()
                };
                let sea = cfg.sea_level_m;
                let land: Vec<bool> = cells
                    .iter()
                    .map(|c| pbd_core::planet_gen::surface_altitude(&cfg, c.direction) >= sea)
                    .collect();
                let mut seen = vec![false; cells.len()];
                let mut sizes = Vec::new();
                for start in 0..cells.len() {
                    if !land[start] || seen[start] {
                        continue;
                    }
                    let mut stack = vec![start];
                    seen[start] = true;
                    let mut size = 0usize;
                    while let Some(index) = stack.pop() {
                        size += 1;
                        for &next in &cells[index].neighbors {
                            if land[next] && !seen[next] {
                                seen[next] = true;
                                stack.push(next);
                            }
                        }
                    }
                    sizes.push(size);
                }
                sizes.sort_unstable_by(|a, b| b.cmp(a));
                let land_total: usize = sizes.iter().sum::<usize>().max(1);
                let top5: usize = sizes.iter().take(5).sum();
                println!(
                    "{scale:>5.1} {bias:>5.2} {:>6.1} {:>7} {:>9.1} {:>8.1}",
                    100.0 * land_total as f32 / cells.len() as f32,
                    sizes.len(),
                    100.0 * sizes.first().copied().unwrap_or(0) as f32 / land_total as f32,
                    100.0 * top5 as f32 / land_total as f32,
                );
            }
        }
    }

    /// Flood-fill the land on a level-`n` dual sphere and report the connected
    /// components by share of the whole body. A measurement instrument: the
    /// question "is this one continent or several" is not answerable by looking
    /// at an orbit capture, because a land bridge one cell wide joins two
    /// masses that read as separate.
    #[test]
    #[ignore = "a report: cargo test -p pbd-app --lib landmass_report -- --ignored --nocapture"]
    fn landmass_report() {
        let cells = super::super::topology::dual_sphere(6);
        let sea = terrain_config().sea_level_m;
        let land: Vec<bool> = cells
            .iter()
            .map(|c| surface_height(c.direction) >= sea)
            .collect();
        let mut seen = vec![false; cells.len()];
        let mut sizes = Vec::new();
        for start in 0..cells.len() {
            if !land[start] || seen[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut size = 0usize;
            while let Some(index) = stack.pop() {
                size += 1;
                for &next in &cells[index].neighbors {
                    if land[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
            sizes.push(size);
        }
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        let total = cells.len() as f32;
        let land_total: usize = sizes.iter().sum();
        println!(
            "{} cells, land {:.1}% in {} masses",
            cells.len(),
            100.0 * land_total as f32 / total,
            sizes.len()
        );
        for (rank, size) in sizes.iter().take(12).enumerate() {
            println!(
                "  #{:<2} {:>7} cells  {:>5.2}% of the body  {:>5.1}% of the land",
                rank + 1,
                size,
                100.0 * *size as f32 / total,
                100.0 * *size as f32 / land_total as f32
            );
        }
        let islands = sizes.iter().filter(|s| **s < 40).count();
        println!("  masses under 40 cells (islands): {islands}");
    }
}
