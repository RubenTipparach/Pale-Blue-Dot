//! The towns in the world (`cities-in-the-world`, slice 1): a settlement
//! built into the ground at its site and drawn with the mockup's own pieces
//! and pixels.
//!
//! Once a world's sites are on disk, the home town is read from the world's
//! save, or, the first time, laid from its template onto the finest cells
//! round its anchor (`pbd_core::settlement::chart`) and stored
//! (`settlement::record`, slice 3a). It is built from the record only once
//! the record is on disk, and always from the record: the ground under it
//! is terraced (`settlement::ground`, installed where every height is read,
//! and the planet rebuilt round the player), and its buildings are cut from
//! their cells' real corners (`settlement::pieces`). The town is one entity
//! with a mesh per texture, lit by the field as a drop or a craft is.
//!
//! Every village, walled town and harbour site stands (slices 4a, 4b and
//! 4d): each is laid and stored on the
//! world's first open, its ground installed with every other town's, and its
//! pieces cut and faded in only within [`STAND_M`] of the viewer. The other
//! kinds follow, a kind at a time.

use crate::field_light::{
    BakedField, Faded, LitByField, LitLikeTerrain, RoomLights, SkyShare, UNBAKED, UNBAKED_BEFORE,
};
use crate::planet::PlanetRenderFrame;
use crate::planet::lattice::Lattice;
use crate::planet::shadow::{CasterChunk, TownCasting};
use crate::saves::WorldSave;
use crate::sites::WorldSites;
use crate::walking::{EYE_HEIGHT, HALF_HEIGHT, Structures, Walker, WalkingState};
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use pbd_core::planet_gen::{self, TerrainConfig};
use pbd_core::records::Author;
use pbd_core::settlement::chart::{Chart, Patch};
use pbd_core::settlement::ground::{self, Ground, TownGround};
use pbd_core::settlement::pieces::{BuildingSolids, MeshBuf, Meshes, RoomLight, smithy};
use pbd_core::settlement::record::{self, Stored, Town};
use pbd_core::settlement::sea;
use pbd_core::settlement::{Kits, Template};
use pbd_core::sites::{Site, SiteKind};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

/// How far round a site its cells are fetched, metres: the village's grid
/// reaches 82 m from its centre, and the margin rings a few more.
pub const PATCH_M: f32 = 130.0;

/// How far round a site of `kind` its cells are fetched, metres: a
/// harbour's further by the most its anchor may be shifted toward its sea
/// (slice 4d).
pub fn patch_m(kind: SiteKind) -> f32 {
    match kind {
        SiteKind::Harbour => PATCH_M + sea::SHIFT_RINGS as f32 * 3.0,
        _ => PATCH_M,
    }
}

fn asset(path: &str) -> PathBuf {
    crate::paths::assets_dir().join(path)
}

/// `assets/config/kits.ron`, checked.
pub fn load_kits() -> Kits {
    let path = asset("config/kits.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let kits: Kits = ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    kits.validate()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    kits
}

/// A settlement template, `assets/settlements/v1/<name>.json`.
pub fn load_template(name: &str) -> Template {
    let path = asset(&format!("settlements/v1/{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[derive(Deserialize)]
struct Manifest {
    textures: Vec<ManifestTexture>,
}

#[derive(Deserialize)]
struct ManifestTexture {
    name: String,
    #[allow(dead_code)]
    width: u32,
    #[allow(dead_code)]
    height: u32,
    repeat_m: f32,
    /// Cut out where it is clear, as the mockup's net is (task 4.2c).
    #[serde(default)]
    cut: bool,
}

fn load_manifest() -> Manifest {
    let path = asset("textures/settlement/manifest.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Metres one repeat of each town texture covers, from its manifest.
pub fn load_repeats() -> BTreeMap<String, f32> {
    load_manifest()
        .textures
        .into_iter()
        .map(|t| (t.name, t.repeat_m))
        .collect()
}

/// The town textures cut out where they are clear (task 4.2c), from the
/// manifest: drawn alpha-masked, and casting no shadow, since the shadow
/// pass casts whole triangles.
pub fn cut_textures() -> &'static BTreeSet<String> {
    static CUT: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    CUT.get_or_init(|| {
        load_manifest()
            .textures
            .into_iter()
            .filter(|t| t.cut)
            .map(|t| t.name)
            .collect()
    })
}

/// A town built from its record, before it is in the world.
pub struct Laid {
    pub site: u32,
    pub name: String,
    pub chart: Chart,
    pub patch: Patch,
    /// The terrace, metres over the planet's radius.
    pub terrace_m: f32,
    pub ground: TownGround,
    pub meshes: Meshes,
    /// Each building's solids, for the walker (slice 2a).
    pub solids: Vec<BuildingSolids>,
    /// Each building's inside faces, by texture (`sun-shadows` decision 7).
    pub rooms: Vec<Meshes>,
    /// What burns in each building's rooms (decision 7a).
    pub lights: Vec<Vec<RoomLight>>,
    /// Its dressing things standing, and those left off its chart (task
    /// 4.2c).
    pub dressing: (usize, usize),
    /// Its dressing's faces in `meshes`, a run of vertices a texture
    /// (`crab-breeze-lessons` rank 5).
    pub props: BTreeMap<String, (usize, usize)>,
    /// Its shadow casters, chunked ([`casting`]) on the cut's own task so a
    /// town's standing frame does not (`descent-spikes`); `None` where it
    /// was cut another way, and `spawn_town` chunks them then.
    pub casting: Option<std::sync::Arc<TownCasting>>,
}

/// The drawn sea's surface, metres over the radius: the layers' sea level
/// less the depth the water pass draws its sheet under it (`water.ron`'s
/// `depth_offset_m`), which is what boats float on.
pub fn sheet_m(config: &TerrainConfig, water: &crate::config::WaterSettings) -> f32 {
    config.sea_level_m - water.depth_offset_m
}

/// The patch of the live planet's finest cells round a direction.
pub fn patch_round(direction: Vec3, radius_m: f32, reach_m: f32) -> Patch {
    patch_at(crate::planet::finest_level(), direction, radius_m, reach_m)
}

/// The patch of a world's finest cells round a direction: its own level
/// (`intro-cutscene` 23y), so a level-12 world's 2.83 m cells hold a
/// template's grid as a level-11 world's do. What a town of `config` is laid
/// and cut on, whichever world is live.
pub fn patch_for(config: &TerrainConfig, direction: Vec3, reach_m: f32) -> Patch {
    patch_at(config.finest_level, direction, config.radius_m, reach_m)
}

fn patch_at(level: u8, direction: Vec3, radius_m: f32, reach_m: f32) -> Patch {
    let locals = Lattice::default().cells_in_band(level, direction, 0.0, reach_m / radius_m);
    Patch {
        keys: locals
            .iter()
            .map(|l| pbd_core::cell_key::key(l.point.into()).unwrap_or(u32::MAX))
            .collect(),
        cells: locals.into_iter().map(|l| l.cell).collect(),
    }
}

/// The natural ground's layer at a direction, metres over the radius.
fn natural(config: &TerrainConfig) -> impl Fn(Vec3) -> f32 + '_ {
    |d: Vec3| planet_gen::surface_altitude(config, d).floor()
}

/// Lay a template at a site, once: its anchor on the site's cell, the
/// layout's east along the cell's side nearest east turned by the site's
/// seed (`record::turn`; the home village does not turn), and the terrace
/// from the natural ground (`record::lay`). What this returns is stored, and
/// the town is built from the store.
pub fn lay_out(site: &Site, template: &Template, config: &TerrainConfig) -> Result<Town, String> {
    let patch = patch_for(config, site.direction, patch_m(site.kind));
    lay_on(site, template, config, &patch)
}

fn lay_on(
    site: &Site,
    template: &Template,
    config: &TerrainConfig,
    patch: &Patch,
) -> Result<Town, String> {
    let at = patch.nearest(site.direction).ok_or("an empty patch")?;
    let (_, east) = pbd_core::geo::north_east(patch.cells[at].direction);
    let sides = patch.cells[at].corners.len();
    let turn = if site.home { 0 } else { record::turn(site.id) };
    let d0 = (patch.side_toward(at, east) + turn) % sides;
    if template.sea {
        // A harbour faces its sea (slice 4d): its turn and an anchor shift
        // are chosen from the ground, ties going to the site's own turn.
        let anchor = record::template_anchor(template);
        let sea_m = config.sea_level_m;
        let (cell, side, share) =
            sea::placement(template, patch, at, d0, anchor, natural(config), sea_m)?;
        info!(
            "{}: the harbour lies with {:.0}% of its cells agreeing about the sea",
            site.name,
            share * 100.0
        );
        return record::lay_at_sea(template, site.id, patch, cell, side, natural(config), sea_m);
    }
    record::lay(template, site.id, patch, at, d0, natural(config))
}

/// Build a town from its definition: its ground and its pieces, cut on the
/// cells it was laid on, and the masonry of `template`, the template it was
/// laid from (slice 4c). `repeat_m` is how far a texture repeats.
pub fn build(
    site: &Site,
    town: &Town,
    template: Option<&Template>,
    kits: &Kits,
    repeat_m: &dyn Fn(&str) -> f32,
    config: &TerrainConfig,
) -> Result<Laid, String> {
    build_yielding(
        site,
        town,
        template,
        kits,
        repeat_m,
        config,
        &BTreeSet::new(),
        &record::Looks::new(),
    )
}

/// [`build`], its path stairs (`path-stairs`) yielding to the cells in
/// `yielded`, by exact key: the town's cells that hold a player's edit
/// ([`edited_cells`]); each building drawn with its look in `looks`
/// (`town_growth::looks`: weathered, dark).
#[allow(clippy::too_many_arguments)]
pub fn build_yielding(
    site: &Site,
    town: &Town,
    template: Option<&Template>,
    kits: &Kits,
    repeat_m: &dyn Fn(&str) -> f32,
    config: &TerrainConfig,
    yielded: &BTreeSet<u32>,
    looks: &record::Looks,
) -> Result<Laid, String> {
    let patch = patch_for(config, site.direction, patch_m(site.kind));
    let built = record::build_town_looking(
        town,
        template,
        &patch,
        kits,
        repeat_m,
        config.radius_m,
        natural(config),
        &|k| yielded.contains(&k),
        looks,
    )?;
    Ok(Laid {
        site: site.id,
        name: site.name.clone(),
        chart: built.chart,
        patch,
        terrace_m: town.terrace as f32,
        ground: built.ground,
        meshes: built.meshes,
        solids: built.solids,
        rooms: built.rooms,
        lights: built.lights,
        dressing: (built.dressing, built.dressing_skipped),
        props: built.props,
        casting: None,
    })
}

/// The exact keys of a town's cells, laid or over the sea, that hold a
/// player's edit in `save`: what its path stairs yield to (`path-stairs`).
pub fn edited_cells(save: Option<&WorldSave>, town: &Town) -> BTreeSet<u32> {
    let Some(save) = save.filter(|s| !s.edits.is_empty()) else {
        return BTreeSet::new();
    };
    town.cells
        .iter()
        .chain(&town.over_sea)
        .map(|c| c.2)
        .filter(|&k| !save.edits.for_cell(k).is_empty())
        .collect()
}

/// A site's town as the world's save holds it.
pub fn stored(save: &WorldSave, site: u32) -> Stored {
    record::from_records(&save.records, site)
}

/// Queue a freshly laid town into the save, as the world's creation, and
/// name its record kinds in the identity. The sequence of its last line
/// (the settlement's), or `None` when the save has failed.
pub fn store(save: &mut WorldSave, town: &Town) -> Option<u64> {
    // Its people's roll is fixed with it (`player-character` design 11): a
    // town laid now has never been seen, so it rolls women and men.
    let mut records = vec![pbd_core::townsfolk::people_record(
        town.site,
        pbd_core::townsfolk::first_roll(crate::planet::generator_version(), false),
    )];
    records.extend(record::to_records(town));
    let seq = save.store(&Author::Creation, records)?;
    save.note_record_kinds(&[
        (record::BUILDING_RECORD, record::RECORD_SCHEMA),
        (record::SETTLEMENT_RECORD, record::RECORD_SCHEMA),
        (
            pbd_core::townsfolk::PEOPLE_RECORD,
            pbd_core::townsfolk::PEOPLE_SCHEMA,
        ),
    ]);
    Some(seq)
}

/// A site's town: the one its save holds, or one laid now from `template`
/// and queued to the save, with the sequence to wait for (0 when nothing was
/// written). A damaged record is an error, and nothing is written over it.
///
/// `None` is a site left unsettled (task 4.4): one already stored so, or one
/// whose ground holds a player's edit, which is stored so now and never
/// laid, so the town never buries the player's work.
pub fn ensure(
    save: &mut WorldSave,
    site: &Site,
    template: &Template,
    config: &TerrainConfig,
) -> Result<(Option<Town>, u64), String> {
    match stored(save, site.id) {
        Stored::Town(town) => Ok(match raise_forge(save, &town, template) {
            Some((raised, seq)) => (Some(raised), seq),
            None => (Some(town), 0),
        }),
        Stored::Unsettled => Ok((None, 0)),
        Stored::Damaged(why) => Err(why),
        Stored::None => {
            let patch = patch_for(config, site.direction, patch_m(site.kind));
            let town = lay_on(site, template, config, &patch)?;
            let (_, ground) = record::ground_of(&town, &patch, config.radius_m, natural(config))?;
            if ground.touches(&save.edits) {
                let seq = save
                    .store(
                        &Author::Creation,
                        vec![record::unsettled_record(
                            site.id,
                            "the player had changed its ground",
                        )],
                    )
                    .ok_or("the save refused the unsettled site")?;
                save.note_record_kinds(&[(record::UNSETTLED_RECORD, record::RECORD_SCHEMA)]);
                return Ok((None, seq));
            }
            let seq = store(save, &town).ok_or("the save refused the town")?;
            Ok((Some(town), seq))
        }
    }
}

/// The author an old town's smithy is raised by (`playtest-fixes` design 6):
/// `@wtowns:settlement/<site>`.
pub fn forge_author(site: u32) -> Author {
    Author::World {
        process: "towns".into(),
        kind: record::SETTLEMENT_RECORD.into(),
        id: u64::from(site),
    }
}

/// The exact cell keys the player's built pieces and their construction
/// sites' plans stand on.
pub fn built_cells(save: &WorldSave) -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    for piece in pbd_core::building::from_records(&save.records).values() {
        out.extend(piece.shape.cells());
    }
    for body in pbd_core::building::site::sites(&save.records).values() {
        out.insert(body.chart.origin);
        if let Some((_, charted)) = crate::construction::chart_site(body) {
            out.extend(charted.iter().flat_map(|(_, p)| p.shape.cells()));
        }
    }
    out
}

/// An old town (layout 1 or 2) given its smithy (`playtest-fixes` design 6,
/// the owner's survey P5, 2026-11-26): its settlement record moved to its
/// raised layout by the world through the durable path, where none of the
/// smithy's cells holds anything made since. The raised town and the
/// sequence to wait for, or `None` where it is left as it is (it has its
/// forge, its template has none, a cell is taken, or the save refused).
pub fn raise_forge(save: &mut WorldSave, town: &Town, template: &Template) -> Option<(Town, u64)> {
    record::raised_layout(town.layout)?;
    record::smithy_keys(town, template)?;
    // Anything made there since the town was laid: an edit of any author, a
    // cell the player's lines touched, a piece or a site's plan.
    let built = built_cells(save);
    let raised = record::raise_forge(town, template, &|k| {
        built.contains(&k) || !save.edits.for_cell(k).is_empty() || save.yields.has_cell(k)
    });
    let Some(raised) = raised else {
        info!(
            "TOWN_FORGE site {} stays at layout {}: something made stands on its smithy",
            town.site, town.layout
        );
        return None;
    };
    let proposal = pbd_core::records::Proposal {
        edits: Vec::new(),
        records: vec![record::settlement_record(&raised)],
    };
    match save.propose(&forge_author(town.site), proposal) {
        Ok(Some(seq)) => {
            info!(
                "TOWN_FORGE site {} raised from layout {} to {}: its smithy stands",
                town.site, town.layout, raised.layout
            );
            Some((raised, seq))
        }
        Ok(None) => None,
        Err(refusal) => {
            info!("TOWN_FORGE site {} refused: {refusal:?}", town.site);
            None
        }
    }
}

/// Metres from the viewer within which a town stands (slice 4a): at
/// 1.2 km a house is a few pixels.
pub const STAND_M: f32 = 1200.0;
/// Metres past which a standing town is dropped. The gap keeps one from
/// standing and dropping on every step across the line.
pub const DROP_M: f32 = 1500.0;
/// Seconds a town takes to fade in or out (priority 1: no pop-in).
pub const FADE_S: f32 = 1.0;

/// What the towns are built from: the kits, the templates and the textures.
#[derive(Resource, Clone)]
pub struct TownAssets {
    pub kits: Arc<Kits>,
    pub village: Template,
    /// The walled town (slice 4b).
    pub walled: Template,
    /// The harbour (slice 4d).
    pub harbour: Template,
    /// The desert town (slice 4e).
    pub desert: Template,
    /// The tundra camp (slice 4g).
    pub tundra: Template,
    /// The jungle village (slice 4i).
    pub jungle: Template,
    pub repeats: Arc<BTreeMap<String, f32>>,
    /// `assets/config/towns.ron`.
    pub draw: TownDraw,
}

/// How a standing town is drawn: `assets/config/towns.ron`.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct TownDraw {
    /// How many of the sun's cascades, finest first, a dressing thing casts
    /// into (`crab-breeze-lessons` rank 5): 1 to 4.
    pub dressing_cascades: usize,
}

impl TownDraw {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=crate::planet::shadow::CASCADE_COUNT).contains(&self.dressing_cascades) {
            return Err(format!(
                "dressing_cascades is {}, not 1 to {}",
                self.dressing_cascades,
                crate::planet::shadow::CASCADE_COUNT
            ));
        }
        Ok(())
    }
}

/// `assets/config/towns.ron`, checked.
pub fn load_town_draw() -> TownDraw {
    let path = asset("config/towns.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let draw: TownDraw = ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    draw.validate()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    draw
}

impl TownAssets {
    /// The shipped kits, templates and texture repeats.
    pub fn load() -> Self {
        Self {
            kits: Arc::new(load_kits()),
            village: load_template("village"),
            walled: load_template("town"),
            harbour: load_template("coast"),
            desert: load_template("desert"),
            tundra: load_template("tundra"),
            jungle: load_template("jungle"),
            repeats: Arc::new(load_repeats()),
            draw: load_town_draw(),
        }
    }

    /// The template a kind of site is laid from, where one is shipped: the
    /// village's, the walled town's, the harbour's, the desert's, the
    /// tundra's and the jungle's so far (slice 4 adds a kind at a time).
    pub fn template_for(&self, kind: SiteKind) -> Option<&Template> {
        match kind {
            SiteKind::Village => Some(&self.village),
            SiteKind::Walled => Some(&self.walled),
            SiteKind::Harbour => Some(&self.harbour),
            SiteKind::Desert => Some(&self.desert),
            SiteKind::Tundra => Some(&self.tundra),
            SiteKind::Jungle => Some(&self.jungle),
            _ => None,
        }
    }

    /// The template a stored town names, by its scene.
    pub fn template_named(&self, scene: &str) -> Option<&Template> {
        [
            &self.village,
            &self.walled,
            &self.harbour,
            &self.desert,
            &self.tundra,
            &self.jungle,
        ]
        .into_iter()
        .find(|t| t.scene == scene)
    }

    /// How far each texture repeats, metres, as the cutter asks it.
    pub fn repeat(&self) -> impl Fn(&str) -> f32 + Clone + Send + Sync + 'static {
        let repeats = self.repeats.clone();
        move |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0)
    }
}

/// A town the world holds, read back from its save (slice 4a). Its ground is
/// installed wherever the viewer is; its pieces stand only in range.
#[derive(Clone, Debug)]
pub struct Held {
    pub site: Site,
    pub town: Town,
}

impl Held {
    /// Its anchor at its terrace, in the planet's frame.
    pub fn point(&self, radius_m: f32) -> Vec3 {
        self.site.direction * (radius_m + self.town.terrace as f32)
    }
}

/// A town standing in the world.
#[derive(Clone, Debug)]
pub struct Standing {
    pub site: u32,
    pub name: String,
    pub anchor: Vec3,
    pub terrace_m: f32,
    pub entity: Entity,
    /// Its buildings' place in the walker's [`Structures`].
    first: usize,
    count: usize,
    /// How much of it is drawn, 0..1, and whether it is going.
    shown: f32,
    leaving: bool,
}

/// Every town the world holds, the ones standing now, and the site list they
/// were built for.
#[derive(Resource, Default)]
pub struct Towns {
    for_sites: Option<Vec<u32>>,
    /// Towns laid and queued to the save: none is shown until the writer's
    /// mark passes this line, the last one's (decision 8: written before it
    /// is shown).
    writing: Option<u64>,
    /// The sites laid and waiting on that mark.
    waiting: Vec<Site>,
    /// Every town the world holds, by site id.
    pub held: Vec<Held>,
    /// The sites left unsettled (task 4.4), by id.
    pub unsettled: Vec<u32>,
    pub standing: Vec<Standing>,
    /// Towns being cut on the pool, by site (decision 5: published whole).
    cutting: Vec<(u32, Task<Result<Laid, String>>)>,
    /// Standing towns whose record changed (a wall broken or mended,
    /// `townsfolk` design 29), to be cut again and swapped in whole.
    pub recut: BTreeSet<u32>,
    /// Each standing town's chart and patch, for finding a layout cell's
    /// place on the planet (a broken wall's gap).
    pub charts: BTreeMap<u32, Arc<(Chart, Patch)>>,
}

impl Towns {
    /// The towns a world holds and the sites it left unsettled, standing
    /// nowhere yet: what the map reads (and its tests make).
    pub fn holding(held: Vec<Held>, unsettled: Vec<u32>) -> Self {
        Self {
            held,
            unsettled,
            ..default()
        }
    }

    /// The towns of a world the loading thread opened (`loading-screen`
    /// decision 1): read or laid, on disk, and their ground installed before
    /// the planet was built, so `build_towns` has nothing left to do for
    /// `sites` and the planet is not rebuilt. They stand as the viewer nears.
    pub fn opened(sites: Vec<u32>, held: Vec<Held>, unsettled: Vec<u32>) -> Self {
        Self {
            for_sites: Some(sites),
            held,
            unsettled,
            ..default()
        }
    }

    /// Whether nothing is in hand: no town waiting on the disk, none being
    /// cut, none fading in. The loading screen waits for it.
    pub fn settled(&self) -> bool {
        self.writing.is_none()
            && self.cutting.is_empty()
            && self.standing.iter().all(|s| s.leaving || s.shown >= 1.0)
    }

    /// Whether a site's town is built: laid, stored and read back, so it
    /// stands when the viewer comes near (the map's highlight).
    pub fn built(&self, site: u32) -> bool {
        self.held.iter().any(|h| h.site.id == site) || self.waiting.iter().any(|s| s.id == site)
    }

    /// One town standing with `count` buildings at the head of the walker's
    /// [`Structures`], for a test that puts them there itself.
    #[cfg(test)]
    pub fn standing_alone(site: u32, count: usize) -> Self {
        Self {
            standing: vec![Standing {
                site,
                name: String::new(),
                anchor: Vec3::Y,
                terrace_m: 0.0,
                entity: Entity::PLACEHOLDER,
                first: 0,
                count,
                shown: 1.0,
                leaving: false,
            }],
            ..default()
        }
    }

    /// Where the `n`th building of a site's town is in the walker's
    /// [`Structures`], while the town stands.
    pub fn index(&self, site: u32, n: usize) -> Option<usize> {
        self.standing
            .iter()
            .find(|s| s.site == site)
            .filter(|s| n < s.count)
            .map(|s| s.first + n)
    }
}

/// Put the walker back on the ground once the towns are built: a capture
/// that starts in a town (`--at`) stands on its terrace, not on the ground
/// that was there before it.
#[derive(Resource)]
pub struct RespawnInTown;

/// The root of a town's meshes.
#[derive(Component)]
pub struct TownRoot;

/// A town's flame: unlit, so it is not faded with the town's pieces but
/// shown once the town is more than half there.
#[derive(Component)]
pub struct TownFlame;

/// Build the towns once a world's sites are on disk: an exclusive system,
/// because it installs the ground and rebuilds the planet round the player.
///
/// A town the save holds is built from its records. One it does not hold is
/// laid from the template, queued to the save, and built from the records
/// once they are on disk. A town whose record is damaged is not built, and
/// nothing is written over it.
pub fn build_towns(world: &mut World) {
    let Some(sites) = world
        .get_resource::<WorldSites>()
        .and_then(|w| w.ready())
        .map(<[Site]>::to_vec)
    else {
        return;
    };
    let ids: Vec<u32> = sites.iter().map(|s| s.id).collect();
    if world.resource::<Towns>().for_sites.as_ref() != Some(&ids) {
        start_towns(world, &sites, ids);
        return;
    }
    let Some(seq) = world.resource::<Towns>().writing else {
        return;
    };
    let Some(save) = world.get_resource::<WorldSave>() else {
        return;
    };
    if let Some(why) = save.failure() {
        error!("the towns were not saved, so none is shown: {why}");
        let mut towns = world.resource_mut::<Towns>();
        towns.writing = None;
        towns.waiting.clear();
        towns.held.clear();
        return;
    }
    if save.committed() < seq {
        return;
    }
    let waiting = std::mem::take(&mut world.resource_mut::<Towns>().waiting);
    world.resource_mut::<Towns>().writing = None;
    let read = read_back(world.resource::<WorldSave>(), waiting);
    world.resource_mut::<Towns>().held.extend(read);
    settle(world);
}

/// Take down the towns standing and put in the ones the loading thread read
/// or laid for the world just opened (`new-world-arrival` decision 2): its
/// ground is installed already, by the thread, and they stand as they come
/// into range as at launch.
pub fn replace(world: &mut World, towns: Towns) {
    let old: Vec<Entity> = world
        .resource::<Towns>()
        .standing
        .iter()
        .map(|t| t.entity)
        .collect();
    for entity in old {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    world.insert_resource(Structures::default());
    world.insert_resource(crate::planet::shadow::TownCasters::default());
    crate::townsfolk::on_replace(world);
    world.insert_resource(towns);
}

/// A new site list: take down the old towns, and read or lay every site's
/// town that has a template.
fn start_towns(world: &mut World, sites: &[Site], ids: Vec<u32>) {
    let old: Vec<Entity> = world
        .resource::<Towns>()
        .standing
        .iter()
        .map(|t| t.entity)
        .collect();
    for entity in old {
        if let Ok(e) = world.get_entity_mut(entity) {
            e.despawn();
        }
    }
    *world.resource_mut::<Towns>() = Towns {
        for_sites: Some(ids),
        ..default()
    };
    world.insert_resource(Structures::default());
    world.insert_resource(crate::planet::shadow::TownCasters::default());
    ground::install(None);
    let mut sites: Vec<Site> = {
        let assets = world.resource::<TownAssets>();
        sites
            .iter()
            .filter(|s| assets.template_for(s.kind).is_some())
            .cloned()
            .collect()
    };
    if sites.is_empty() {
        return;
    }
    sites.sort_by_key(|s| s.id);
    if !world.contains_resource::<WorldSave>() {
        warn!("the towns are not built: there is no save to keep them in");
        return;
    }
    let config = *crate::planet::terrain_config();
    let Opened {
        held,
        waiting,
        wait,
        unsettled,
    } = world.resource_scope(|world, mut save: Mut<WorldSave>| {
        read_or_lay(&mut save, &sites, world.resource::<TownAssets>(), &config)
    });
    let mut towns = world.resource_mut::<Towns>();
    towns.held = held;
    towns.unsettled = unsettled;
    if wait > 0 {
        info!("the towns laid out now are shown once they are in the save");
        towns.writing = Some(wait);
        towns.waiting = waiting;
        return;
    }
    settle(world);
}

/// What [`read_or_lay`] found: the towns the save holds, the ones laid now
/// and waiting on the writer's mark `wait`, and the sites left unsettled.
#[derive(Default)]
pub struct Opened {
    pub held: Vec<Held>,
    pub waiting: Vec<Site>,
    pub wait: u64,
    pub unsettled: Vec<u32>,
}

/// Every templated site's town, in site-id order: read from the save, or
/// laid from its template and stored (`ensure`). The one place a world's
/// towns are read or laid, for the opening's loading thread
/// (`loading-screen` decision 1) and for a world opened from the saves page.
pub fn read_or_lay(
    save: &mut WorldSave,
    sites: &[Site],
    assets: &TownAssets,
    config: &TerrainConfig,
) -> Opened {
    let mut sites: Vec<Site> = sites
        .iter()
        .filter(|s| assets.template_for(s.kind).is_some())
        .cloned()
        .collect();
    sites.sort_by_key(|s| s.id);
    let started = std::time::Instant::now();
    let mut opened = Opened::default();
    let mut laid = 0usize;
    for site in sites {
        let template = assets.template_for(site.kind).expect("chosen for one");
        if stored(save, site.id) == Stored::None {
            laid += 1;
        }
        match ensure(save, &site, template, config) {
            Ok((Some(_), seq)) if seq > 0 => {
                opened.wait = opened.wait.max(seq);
                opened.waiting.push(site);
            }
            // Read, or stored with nothing to wait for (a save with no
            // disk behind it): built from the records all the same.
            Ok((Some(_), _)) => match stored(save, site.id) {
                Stored::Town(town) => opened.held.push(Held { site, town }),
                other => error!("{} does not read from the save: {other:?}", site.name),
            },
            Ok((None, seq)) => {
                opened.wait = opened.wait.max(seq);
                opened.unsettled.push(site.id);
                info!(
                    "{} is unsettled: the player's work is on its ground",
                    site.name
                );
            }
            Err(why) => error!("{} is not built: {why}", site.name),
        }
    }
    info!(
        "towns: {} read, {laid} of them laid out now, {} waiting on the disk, {} unsettled, in {:.2} s",
        opened.held.len(),
        opened.waiting.len(),
        opened.unsettled.len(),
        started.elapsed().as_secs_f32()
    );
    opened
}

/// The towns laid now, read back once the writer's mark has passed them
/// (decision 8: written before shown).
pub fn read_back(save: &WorldSave, waiting: Vec<Site>) -> Vec<Held> {
    let mut read = Vec::new();
    for site in waiting {
        match stored(save, site.id) {
            Stored::Town(town) => read.push(Held { site, town }),
            other => error!(
                "{} was written and does not read back: {other:?}",
                site.name
            ),
        }
    }
    info!("{} towns are in the save", read.len());
    read
}

/// Every held town's ground, with its lamps, in site-id order, and the towns
/// whose ground could be made. What `settle` installs, and what the loading
/// thread installs before it builds the planet.
pub fn grounds_of(
    mut held: Vec<Held>,
    assets: &TownAssets,
    config: &TerrainConfig,
) -> (Vec<TownGround>, Vec<Held>) {
    held.sort_by_key(|h| h.site.id);
    let mut grounds = Vec::new();
    let mut kept = Vec::new();
    for h in held {
        let patch = patch_for(config, h.site.direction, patch_m(h.site.kind));
        let template = assets.template_named(&h.town.template);
        match record::ground_of(&h.town, &patch, config.radius_m, natural(config)) {
            Ok((chart, g)) => {
                // Its street lamps and lanterns (task 5.2), from its template.
                let lamps = template
                    .map(|t| record::lamps_of(&h.town, t, &chart, &patch))
                    .unwrap_or_default();
                let g = g.with_lamps(lamps);
                // A city world's towns are paved (`intro-cutscene` 23y).
                let g = if config.cities.is_some() {
                    g.paved(pbd_core::terrain::Material::Stone)
                } else {
                    g
                };
                // Where the town stands: a harbour lies up to its shift from
                // its site's marker (slice 4d).
                let (lat, lon) = pbd_core::geo::lat_lon(g.anchor()).degrees();
                info!(
                    "{}: a {:?} at --at {lat:.5} {lon:.5}, a terrace at {} m, {} lamps",
                    h.site.name,
                    h.site.kind,
                    h.town.terrace,
                    g.lamps().len()
                );
                grounds.push(g);
                kept.push(h);
            }
            Err(why) => error!("{} could not be built: {why}", h.site.name),
        }
    }
    (grounds, kept)
}

/// Where the viewer is in the planet's frame: the camera, or the walker
/// where no camera is active yet.
pub fn viewer(world: &mut World) -> Option<Vec3> {
    let centre = world.get_resource::<PlanetRenderFrame>().map(|f| f.center);
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>();
    if let Some(centre) = centre
        && let Some((_, at)) = cameras.iter(world).find(|(c, _)| c.is_active)
    {
        return Some((at.translation().as_dvec3() - centre).as_vec3());
    }
    let o = crate::sim_origin::origin_of(world);
    let mut walkers =
        world.query_filtered::<&avian3d::prelude::Position, With<crate::walking::Walker>>();
    walkers.iter(world).next().map(|p| o.query_point(p.0))
}

/// Every held town's ground, installed at once, and the planet rebuilt round
/// the player once; then whatever is in range stands, whole, as the ground
/// does.
fn settle(world: &mut World) {
    let started = std::time::Instant::now();
    let config = *crate::planet::terrain_config();
    let held = std::mem::take(&mut world.resource_mut::<Towns>().held);
    let (grounds, kept) = grounds_of(held, world.resource::<TownAssets>(), &config);
    if grounds.is_empty() {
        return;
    }
    let count = grounds.len();
    ground::install(Some(Ground::new(config, grounds)));
    world.resource_mut::<Towns>().held = kept.clone();
    let near = viewer(world)
        .map(|p| p.normalize_or(Vec3::Y))
        .unwrap_or(kept[0].site.direction);
    crate::planet::rebuild_planet(world, near);
    info!(
        "{count} towns' ground installed and the planet rebuilt in {:.2} s",
        started.elapsed().as_secs_f32()
    );
    let at = near * (config.radius_m + 2.0);
    let (kits, repeat) = {
        let assets = world.resource::<TownAssets>();
        (assets.kits.clone(), assets.repeat())
    };
    for h in kept {
        if (h.point(config.radius_m) - at).length() > STAND_M {
            continue;
        }
        let template = world
            .resource::<TownAssets>()
            .template_named(&h.town.template)
            .cloned();
        let yielded = edited_cells(world.get_resource::<WorldSave>(), &h.town);
        let looks = world
            .get_resource::<WorldSave>()
            .map(|s| crate::town_growth::looks(s, &h))
            .unwrap_or_default();
        match build_yielding(
            &h.site,
            &h.town,
            template.as_ref(),
            &kits,
            &repeat,
            &config,
            &yielded,
            &looks,
        ) {
            Ok(laid) => stand(world, &h, laid, 1.0),
            Err(why) => warn!("{} could not be built: {why}", h.site.name),
        }
    }
    if world.contains_resource::<RespawnInTown>() {
        crate::walking::respawn(world);
    }
}

/// A visited world's towns (`intro-cutscene` design 23y), laid in memory
/// and never saved: a world the cutscene visits is not a save, and what
/// follows from its seed is derived. Its ground goes in for its planet's
/// build, and the towns near where the camera comes down are cut for
/// showing.
pub struct VisitedTowns {
    pub sites: Vec<Site>,
    pub grounds: Vec<TownGround>,
    pub laid: Vec<Laid>,
}

impl VisitedTowns {
    /// Survey `config`'s world, lay every templated site's town, make their
    /// ground, and cut those within `reach_m` of `near`, a unit direction.
    /// On the calling thread, for a thread of its own.
    ///
    /// `aim` may move where the camera comes down once the sites are known
    /// (the run over a city): it is handed the town sites and returns the
    /// new landing direction, or `None` to keep `near`.
    pub fn prepare(
        config: &TerrainConfig,
        rules: &pbd_core::sites::SitesConfig,
        assets: &TownAssets,
        near: Vec3,
        reach_m: f32,
        aim: impl FnOnce(&[Site]) -> Option<Vec3>,
    ) -> Self {
        let started = std::time::Instant::now();
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .div_ceil(2);
        let list = pbd_core::sites::generate(rules, config, near, threads);
        let near = aim(&list.sites).unwrap_or(near);
        let mut held = Vec::new();
        for site in &list.sites {
            let Some(template) = assets.template_for(site.kind) else {
                continue;
            };
            match lay_out(site, template, config) {
                Ok(town) => held.push(Held {
                    site: site.clone(),
                    town,
                }),
                Err(why) => warn!("{} is not laid: {why}", site.name),
            }
        }
        let (grounds, kept) = grounds_of(held, assets, config);
        let repeat = assets.repeat();
        let laid: Vec<Laid> = kept
            .iter()
            .filter(|h| pbd_core::sites::arc_m(h.site.direction, near, config.radius_m) <= reach_m)
            .filter_map(|h| {
                let template = assets.template_named(&h.town.template);
                build(&h.site, &h.town, template, &assets.kits, &repeat, config).ok()
            })
            .collect();
        info!(
            "a visited world's towns: {} sites, {} laid, {} cut near the landing, in {:.1} s",
            list.sites.len(),
            grounds.len(),
            laid.len(),
            started.elapsed().as_secs_f32()
        );
        Self {
            sites: list.sites,
            grounds,
            laid,
        }
    }
}

/// Stand a visited world's town (`intro-cutscene` 23y): its pieces only, lit
/// as every town is, with no doors, people or walker's solids, since nobody
/// walks there. The caller despawns the root when the world is left.
pub fn stand_visit(world: &mut World, laid: &Laid) -> Entity {
    let root = spawn_town(world, laid);
    show(world, root, 1.0);
    root
}

/// Whether a town `d` metres from the viewer that is not standing is stood.
pub fn wanted(d: f32) -> bool {
    d < STAND_M
}

/// Whether a standing town `d` metres from the viewer is going: past
/// [`DROP_M`] it goes, and once going it turns back only within [`STAND_M`].
pub fn leaving(d: f32, was: bool) -> bool {
    d > DROP_M || (was && d > STAND_M)
}

/// How much of a town is drawn after `dt` seconds more of its fade, toward
/// whole or toward gone: [`FADE_S`] end to end, and never a jump.
pub fn faded(shown: f32, leaving: bool, dt: f32) -> f32 {
    let step = dt.max(0.0) / FADE_S;
    if leaving {
        (shown - step).max(0.0)
    } else {
        (shown + step).min(1.0)
    }
}

/// Stand the towns that come within [`STAND_M`] of the viewer, cut on the
/// pool, and drop the ones past [`DROP_M`], each faded over [`FADE_S`]
/// (slice 4a).
pub fn stand_in_range(world: &mut World) {
    {
        let towns = world.resource::<Towns>();
        if towns.writing.is_some() || towns.held.is_empty() {
            return;
        }
    }
    let Some(at) = viewer(world) else {
        return;
    };
    let config = *crate::planet::terrain_config();
    let radius = config.radius_m;
    // Cuts that are done stand, unless the viewer has gone on past.
    let mut done = Vec::new();
    world
        .resource_mut::<Towns>()
        .cutting
        .retain_mut(|(site, task)| match block_on(future::poll_once(task)) {
            Some(result) => {
                done.push((*site, result));
                false
            }
            None => true,
        });
    for (site, result) in done {
        let Some(h) = world
            .resource::<Towns>()
            .held
            .iter()
            .find(|h| h.site.id == site)
            .cloned()
        else {
            continue;
        };
        match result {
            Ok(laid) if (h.point(radius) - at).length() <= DROP_M => {
                // A town cut again stands in its own place at once, drawn
                // whole, so it never blinks out (design 29).
                let again = world
                    .resource::<Towns>()
                    .standing
                    .iter()
                    .any(|s| s.site == site);
                if again {
                    drop_town(world, site);
                }
                stand(world, &h, laid, if again { 1.0 } else { 0.0 });
                if again {
                    let root = world
                        .resource_mut::<Towns>()
                        .standing
                        .iter_mut()
                        .find(|s| s.site == site)
                        .map(|s| {
                            s.shown = 1.0;
                            s.entity
                        });
                    if let Some(root) = root {
                        show(world, root, 1.0);
                    }
                }
            }
            Ok(_) => {}
            Err(why) => warn!("{} could not be built: {why}", h.site.name),
        }
    }
    let dt = world
        .get_resource::<Time>()
        .map_or(1.0 / 60.0, |t| t.delta_secs());
    let mut gone = Vec::new();
    let mut fades = Vec::new();
    // The towns that come into range this frame, to be cut. Most frames
    // there are none, so nothing is cloned for them (`town-frame-time`
    // decision 5): a template is a whole town's plan.
    let mut wanted_now = Vec::new();
    {
        let mut towns = world.resource_mut::<Towns>();
        let towns = &mut *towns;
        for h in &towns.held {
            let d = (h.point(radius) - at).length();
            if let Some(s) = towns.standing.iter_mut().find(|s| s.site == h.site.id) {
                s.leaving = leaving(d, s.leaving);
                if towns.recut.contains(&h.site.id)
                    && !towns.cutting.iter().any(|(site, _)| *site == h.site.id)
                {
                    towns.recut.remove(&h.site.id);
                    wanted_now.push(h.clone());
                }
            } else if wanted(d) && !towns.cutting.iter().any(|(site, _)| *site == h.site.id) {
                wanted_now.push(h.clone());
            }
        }
    }
    if !wanted_now.is_empty() {
        // The cells of each that hold a player's edit, which its path
        // stairs yield to (`path-stairs`).
        let yielded: Vec<(BTreeSet<u32>, record::Looks)> = wanted_now
            .iter()
            .map(|h| {
                let save = world.get_resource::<WorldSave>();
                (
                    edited_cells(save, &h.town),
                    save.map(|s| crate::town_growth::looks(s, h))
                        .unwrap_or_default(),
                )
            })
            .collect();
        let assets = world.resource::<TownAssets>();
        let (kits, repeat) = (assets.kits.clone(), assets.repeat());
        // Every template a town can be laid from: the harbour's too, or a
        // harbour coming into range is cut with none of its sea's pieces.
        let cuts: Vec<_> = wanted_now
            .into_iter()
            .zip(yielded)
            .map(|(h, (yielded, looks))| {
                let template = [
                    &assets.village,
                    &assets.walled,
                    &assets.harbour,
                    &assets.desert,
                    &assets.tundra,
                    &assets.jungle,
                ]
                .into_iter()
                .find(|t| t.scene == h.town.template)
                .cloned();
                let id = h.site.id;
                let (kits, repeat) = (kits.clone(), repeat.clone());
                let cascades = assets.draw.dressing_cascades;
                let task = AsyncComputeTaskPool::get().spawn(async move {
                    build_yielding(
                        &h.site,
                        &h.town,
                        template.as_ref(),
                        &kits,
                        &repeat,
                        &config,
                        &yielded,
                        &looks,
                    )
                    .map(|mut laid| {
                        laid.casting = Some(Arc::new(casting(&laid, cascades)));
                        laid
                    })
                });
                (id, task)
            })
            .collect();
        world.resource_mut::<Towns>().cutting.extend(cuts);
    }
    {
        let mut towns = world.resource_mut::<Towns>();
        let towns = &mut *towns;
        for s in &mut towns.standing {
            let before = s.shown;
            s.shown = faded(s.shown, s.leaving, dt);
            if s.shown != before {
                fades.push((s.entity, s.shown));
            }
            if s.leaving && s.shown == 0.0 {
                gone.push(s.site);
            }
        }
    }
    for (entity, shown) in fades {
        show(world, entity, shown);
    }
    for site in gone {
        drop_town(world, site);
    }
}

/// Draw a town's root `shown` of the way in: its pieces through the mask,
/// its flames once it is more than half there.
fn show(world: &mut World, root: Entity, shown: f32) {
    if let Ok(mut e) = world.get_entity_mut(root) {
        e.insert(Faded(1.0 - shown));
    }
    let flames: Vec<Entity> = world
        .get::<Children>(root)
        .map(|c| c.iter().collect::<Vec<Entity>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| world.get::<TownFlame>(c).is_some())
        .collect();
    let visibility = if shown > 0.5 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for flame in flames {
        if let Some(mut v) = world.get_mut::<Visibility>(flame) {
            *v = visibility;
        }
    }
}

/// Take a town out of the world: its meshes, its buildings from the
/// walker's [`Structures`], and its shadow.
fn drop_town(world: &mut World, site: u32) {
    let Some(k) = world
        .resource::<Towns>()
        .standing
        .iter()
        .position(|s| s.site == site)
    else {
        return;
    };
    let gone = world.resource_mut::<Towns>().standing.remove(k);
    if let Ok(e) = world.get_entity_mut(gone.entity) {
        e.despawn();
    }
    crate::townsfolk::on_drop(world, site);
    world.resource_mut::<Towns>().charts.remove(&site);
    if let Some(mut structures) = world.get_resource_mut::<Structures>() {
        let end = (gone.first + gone.count).min(structures.0.len());
        structures.0.drain(gone.first.min(end)..end);
    }
    for s in &mut world.resource_mut::<Towns>().standing {
        if s.first > gone.first {
            s.first -= gone.count;
        }
    }
    if let Some(mut casters) = world.get_resource_mut::<crate::planet::shadow::TownCasters>() {
        casters.0.retain(|(s, _)| *s != site);
    }
    info!("{} is out of range", gone.name);
}

/// Stand a town cut from its record: its meshes, its doors as the save holds
/// them, and its buildings for the walker, drawn `shown` of the way in.
fn stand(world: &mut World, held: &Held, laid: Laid, shown: f32) {
    let site = &held.site;
    let (footprint, margin) = laid.ground.counts();
    // Each door as its save holds it: open where the player left it open,
    // shut where there is no record (slice 2b).
    let mut solids = laid.solids.clone();
    door_states(
        &mut solids,
        site.id,
        world.get_resource::<WorldSave>().map(|s| &s.records),
        world.contains_resource::<OpenDoors>(),
    );
    let first = {
        let mut structures = world.get_resource_or_insert_with(Structures::default);
        let first = structures.0.len();
        structures.0.extend(solids.iter().cloned());
        first
    };
    let entity = spawn_town(world, &laid);
    spawn_doors(world, entity, site.id, &solids);
    // The claim's boundary stones (`town-growth` 4.4), baked props on the
    // natural ground round it.
    let stones = world
        .get_resource::<WorldSave>()
        .map(|s| crate::town_growth::boundary_stones(s, held, crate::planet::terrain_config()))
        .unwrap_or_default();
    crate::builds::spawn_props(world, entity, &stones);
    crate::townsfolk::on_stand(world, held, &laid);
    world
        .resource_mut::<Towns>()
        .charts
        .insert(site.id, Arc::new((laid.chart.clone(), laid.patch.clone())));
    let triangles: usize = laid.meshes.values().map(|m| m.positions.len() / 3).sum();
    let (things, off) = laid.dressing;
    let dressing = match (things, off) {
        (0, 0) => String::new(),
        (n, 0) => format!(", {n} dressing things"),
        (n, off) => format!(", {n} dressing things ({off} off its chart)"),
    };
    info!(
        "{} stands: {} buildings{dressing}, {triangles} triangles in {} textures, a terrace at {} m over {footprint} cells eased over {margin}",
        laid.name,
        held.town.buildings.len(),
        laid.meshes.len(),
        laid.terrace_m,
    );
    world.resource_mut::<Towns>().standing.push(Standing {
        site: laid.site,
        name: laid.name.clone(),
        anchor: site.direction,
        terrace_m: laid.terrace_m,
        entity,
        first,
        count: solids.len(),
        shown,
        leaving: false,
    });
    show(world, entity, shown);
}

/// How far each town texture repeats, metres, as the cutter asks it: the
/// towns' table where they are loaded, else their manifest's.
pub fn repeat_in(world: &World) -> impl Fn(&str) -> f32 + use<> {
    let repeats = world
        .get_resource::<TownAssets>()
        .map(|a| a.repeats.clone())
        .unwrap_or_else(|| Arc::new(load_repeats()));
    move |m: &str| repeats.get(m).copied().filter(|r| *r > 0.0).unwrap_or(2.0)
}

/// The one material a town texture is drawn with (`crab-breeze-lessons`
/// rank 2), by its image and whether it is cut out, kept for the run: every
/// piece, door and craft's cut in it shares it, so the field-lit material
/// made from it is shared too and its meshes batch. No image is a flame;
/// a fire's texture (the forge's coals and flame) is drawn unlit too.
#[derive(Resource, Default)]
pub struct TownMaterials(std::collections::HashMap<MaterialKey, Handle<StandardMaterial>>);

/// A town material's key: its image, whether it is cut out, whether unlit.
type MaterialKey = (Option<AssetId<Image>>, bool, bool);

/// A town texture's material, made the first time it is asked for.
pub(crate) fn town_material(
    world: &mut World,
    image: Option<Handle<Image>>,
    cut: bool,
) -> Handle<StandardMaterial> {
    material_of(world, image, cut, false)
}

/// The material a piece's mesh named `name` is drawn with: a fire's
/// ([`is_fire`]) unlit, both faces, its texture cut out where it is clear
/// if `cut`; any other a town texture's.
pub(crate) fn piece_material(
    world: &mut World,
    name: &str,
    image: Option<Handle<Image>>,
    cut: bool,
) -> Handle<StandardMaterial> {
    material_of(world, image, cut, is_fire(name))
}

fn material_of(
    world: &mut World,
    image: Option<Handle<Image>>,
    cut: bool,
    unlit: bool,
) -> Handle<StandardMaterial> {
    let unlit = unlit || image.is_none();
    let key = (image.as_ref().map(Handle::id), cut, unlit);
    if let Some(handle) = world
        .get_resource::<TownMaterials>()
        .and_then(|m| m.0.get(&key))
    {
        return handle.clone();
    }
    let material = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(match image {
            // A fire's texture (design 26b): unlit, as a flame is, both
            // faces, cut out where it is clear.
            Some(image) if unlit => StandardMaterial {
                base_color_texture: Some(image),
                unlit: true,
                cull_mode: None,
                alpha_mode: if cut {
                    AlphaMode::Mask(0.5)
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            },
            Some(image) => StandardMaterial {
                base_color_texture: Some(image),
                perceptual_roughness: 0.93,
                // A net is see-through between its cords (task 4.2c).
                alpha_mode: if cut {
                    AlphaMode::Mask(0.5)
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            },
            None => StandardMaterial {
                base_color: Color::linear_rgb(FLAME_RGB[0], FLAME_RGB[1], FLAME_RGB[2]),
                unlit: true,
                cull_mode: None,
                ..default()
            },
        });
    world
        .get_resource_or_insert_with(TownMaterials::default)
        .0
        .insert(key, material.clone());
    material
}

/// A cut's faces drawn under `parent` in the towns' textures, in the
/// parent's frame, a flame unlit in [`FLAME_RGB`] as a town's is: a craft's
/// own cut. Each mesh drawn, by its texture's name.
pub(crate) fn spawn_meshes(
    world: &mut World,
    parent: Entity,
    meshes: &Meshes,
) -> Vec<(String, Entity)> {
    let parts: Vec<(String, Mesh, Option<Handle<Image>>)> = {
        let assets = world.resource::<AssetServer>();
        meshes
            .iter()
            .map(|(name, buf)| {
                let image = (name != FLAME).then(|| texture(assets, name));
                (name.clone(), to_mesh(buf), image)
            })
            .collect()
    };
    let cut = cut_textures();
    let mut out = Vec::new();
    for (name, mesh, image) in parts {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = piece_material(world, &name, image, is_fire(&name) && cut.contains(&name));
        let part = world
            .spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()))
            .id();
        world.entity_mut(parent).add_child(part);
        out.push((name, part));
    }
    out
}

/// Open every door when the towns are built, as the player would, and write
/// nothing to the save: the capture flag `--open-doors`.
#[derive(Resource)]
pub struct OpenDoors;

/// A door's leaf in the world (slice 2b): its building and door in the
/// walker's [`Structures`], its record, and how far it has swung (0 shut, a
/// quarter turn open).
#[derive(Component, Clone, Copy, Debug)]
pub struct TownDoor {
    /// Its town's site, and its building's number there.
    pub site: u32,
    pub building: usize,
    pub door: usize,
    pub record: u64,
    pub angle: f32,
}

/// How far a door swings open, and how fast, radians a second.
pub const OPEN_ANGLE: f32 = std::f32::consts::FRAC_PI_2;
pub const SWING_RAD_S: f32 = 5.0;
/// How far from the eye E reaches for a doorway's middle, metres.
pub const DOOR_REACH_M: f32 = 2.2;

/// Each of a town's doors as its save holds it (slice 2b): open where the
/// player left it open, shut where there is no record. `open_all` is the
/// capture flag `--open-doors`, which writes nothing.
pub fn door_states(
    solids: &mut [BuildingSolids],
    site: u32,
    records: Option<&pbd_core::records::Records>,
    open_all: bool,
) {
    for (n, b) in solids.iter_mut().enumerate() {
        let building = record::building_id(site, n as u32);
        for d in &mut b.doors {
            d.open = open_all
                || records
                    .is_some_and(|r| record::door_open(r, record::door_id(building, d.index)));
        }
    }
}

/// A triangle soup as a Bevy mesh.
pub fn to_mesh(buf: &MeshBuf) -> Mesh {
    let count = buf.positions.len() as u32;
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, buf.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, buf.normals.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, buf.uvs.clone())
    .with_inserted_indices(Indices::U32((0..count).collect()))
}

/// A door leaf drawn swung `angle` from shut.
fn leaf_mesh(assets: &TownAssets, b: &BuildingSolids, door: usize, angle: f32) -> Mesh {
    let repeat = |m: &str| {
        assets
            .repeats
            .get(m)
            .copied()
            .filter(|r| *r > 0.0)
            .unwrap_or(2.0)
    };
    let meshes = b.doors[door].mesh(b.frame, angle, &repeat);
    to_mesh(meshes.values().next().expect("a leaf is timber"))
}

/// Each door of a town's buildings as its own entity under the town's root.
fn spawn_doors(world: &mut World, root: Entity, site: u32, solids: &[BuildingSolids]) {
    let image = texture(world.resource::<AssetServer>(), "timber");
    let material = town_material(world, Some(image), false);
    for (n, b) in solids.iter().enumerate() {
        for (k, d) in b.doors.iter().enumerate() {
            let angle = if d.open { OPEN_ANGLE } else { 0.0 };
            let mesh = leaf_mesh(world.resource::<TownAssets>(), b, k, angle);
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
            let door = TownDoor {
                site,
                building: n,
                door: k,
                record: record::door_id(record::building_id(site, n as u32), d.index),
                angle,
            };
            let child = world
                .spawn((
                    Name::new("Door"),
                    Mesh3d(mesh),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    door,
                ))
                .id();
            world.entity_mut(root).add_child(child);
        }
    }
}

/// The walker's eye and look at `position` (a query point): what a door's
/// reach is measured from, for a town's doors and a player's alike.
pub fn eye_and_look(walking: &WalkingState, position: Vec3) -> (Vec3, Vec3) {
    let up = position.normalize_or(Vec3::Y);
    let eye = position + up * (EYE_HEIGHT - HALF_HEIGHT);
    let (heading, pitch) = walking.view();
    (eye, heading * pitch.cos() + up * pitch.sin())
}

/// How far a doorway's middle is from `eye`, if F reaches it: within
/// [`DOOR_REACH_M`] and in front of the look.
pub fn leaf_in_reach(
    eye: Vec3,
    look: Vec3,
    b: &BuildingSolids,
    d: &pbd_core::settlement::pieces::DoorLeaf,
) -> Option<f32> {
    let middle = b.frame.world(Vec3::new(d.middle.x, d.y0 + 1.1, d.middle.y));
    let to = middle - eye;
    let dist = to.length();
    (dist <= DOOR_REACH_M && to.dot(look) >= 0.3 * dist).then_some(dist)
}

/// The door in reach: the nearest doorway within [`DOOR_REACH_M`] of the
/// eye and in front of it. What F opens and what the prompt names.
fn door_in_reach<'a>(
    walking: &WalkingState,
    position: Vec3,
    structures: &Structures,
    towns: &Towns,
    doors: impl Iterator<Item = &'a TownDoor>,
) -> Option<TownDoor> {
    let (eye, look) = eye_and_look(walking, position);
    doors
        .filter_map(|door| {
            let b = structures.0.get(towns.index(door.site, door.building)?)?;
            let d = b.doors.get(door.door)?;
            leaf_in_reach(eye, look, b, d).map(|dist| (dist, *door))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, door)| door)
}

/// Offer the door in reach to the interact key: open it, or shut it.
pub fn offer_doors(
    walking: Option<Res<WalkingState>>,
    walker: Query<&avian3d::prelude::Position, With<Walker>>,
    structures: Option<Res<Structures>>,
    towns: Res<Towns>,
    doors: Query<&TownDoor>,
    mut interact: ResMut<crate::interact::Interact>,
    space: crate::SimSpace,
) {
    let (Some(walking), Some(structures), Ok(position)) = (walking, structures, walker.single())
    else {
        return;
    };
    if !walking.active {
        return;
    }
    let at = space.origin().query_point(position.0);
    let Some(door) = door_in_reach(&walking, at, &structures, &towns, doors.iter()) else {
        return;
    };
    let open = towns
        .index(door.site, door.building)
        .and_then(|i| structures.0.get(i))
        .and_then(|b| b.doors.get(door.door))
        .is_some_and(|d| d.open);
    use crate::interact::{Act, Offer};
    interact.offer(Offer::new(
        if open { Act::ShutDoor } else { Act::OpenDoor },
        pbd_core::locale::tr("towns.door"),
    ));
}

/// F opens or shuts the door in reach ([`door_in_reach`]). The change is
/// the player's, and it is written to the save before the leaf moves; a
/// save that refuses it leaves the door as it was.
#[allow(clippy::too_many_arguments)]
pub fn use_doors(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    walking: Option<Res<WalkingState>>,
    walker: Query<&avian3d::prelude::Position, With<Walker>>,
    structures: Option<ResMut<Structures>>,
    towns: Res<Towns>,
    save: Option<ResMut<WorldSave>>,
    doors: Query<&TownDoor>,
    interact: Option<Res<crate::interact::Interact>>,
    space: crate::SimSpace,
) {
    // A camera that does not walk (a capture's view from above) opens no
    // door.
    let (Some(keys), Some(walking)) = (keys, walking) else {
        return;
    };
    if !keys.just_pressed(KeyCode::KeyF) || !walking.active {
        return;
    }
    if !(walking.captured || walking.scripted) {
        return;
    }
    if !crate::interact::may(interact.as_deref(), crate::interact::Reader::Doors) {
        return;
    }
    let (Some(mut structures), Ok(position)) = (structures, walker.single()) else {
        return;
    };
    let at = space.origin().query_point(position.0);
    let Some(door) = door_in_reach(&walking, at, &structures, &towns, doors.iter()) else {
        return;
    };
    let Some(index) = towns.index(door.site, door.building) else {
        return;
    };
    let leaf = &mut structures.0[index].doors[door.door];
    let open = !leaf.open;
    if let Some(mut save) = save {
        if save
            .store(
                &Author::Player(0),
                vec![record::door_record(door.record, open)],
            )
            .is_none()
        {
            warn!("the save refused the door; it stays as it was");
            return;
        }
        save.note_record_kinds(&[(record::DOOR_RECORD, record::RECORD_SCHEMA)]);
    }
    leaf.open = open;
}

/// Swing each door's leaf toward its state, redrawing it as it goes.
pub fn swing_doors(
    time: Res<Time>,
    structures: Option<Res<Structures>>,
    towns: Res<Towns>,
    assets: Res<TownAssets>,
    mut doors: Query<(&mut TownDoor, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(structures) = structures else {
        return;
    };
    let step = SWING_RAD_S * time.delta_secs().max(1.0 / 60.0);
    for (mut door, mesh) in &mut doors {
        let Some(b) = towns
            .index(door.site, door.building)
            .and_then(|i| structures.0.get(i))
        else {
            continue;
        };
        let Some(leaf) = b.doors.get(door.door) else {
            continue;
        };
        let target = if leaf.open { OPEN_ANGLE } else { 0.0 };
        if door.angle == target {
            continue;
        }
        door.angle = if door.angle < target {
            (door.angle + step).min(target)
        } else {
            (door.angle - step).max(target)
        };
        if let Some(m) = meshes.get_mut(&mesh.0) {
            *m = leaf_mesh(&assets, b, door.door, door.angle);
        }
    }
}

/// A texture of the town's, sampled nearest and repeated.
pub fn texture(assets: &AssetServer, name: &str) -> Handle<Image> {
    assets.load_with_settings(
        format!("textures/settlement/{name}.png"),
        |s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                address_mode_w: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Nearest,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..default()
            });
        },
    )
}

fn spawn_town(world: &mut World, laid: &Laid) -> Entity {
    let centre = world
        .get_resource::<PlanetRenderFrame>()
        .map_or(Vec3::ZERO, |f| f.center.as_vec3());
    let parts: Vec<(String, Mesh, Option<Handle<Image>>, bool)> = {
        let assets = world.resource::<AssetServer>();
        let cut = cut_textures();
        // The outside takes the field vertex by vertex once baked
        // (`BakedField`), its second UV channel unbaked until then; and the
        // bake before that in its vertex colour, which it blends from
        // (`baked-light-ease` 7.4). Both are there from the start, so the
        // mesh's layout never changes and no pipeline is made mid-flight.
        laid.meshes
            .iter()
            .map(|(name, buf)| {
                // A flame is drawn unlit and is no texture, outside as in a
                // room (decision 7a), and is never baked: an unlit material
                // multiplies by a vertex colour, and the bake's would black
                // it (a smithy's forge, `townsfolk` design 26a, is the first
                // flame outside a room). The forge's coals and flame
                // (design 26b) are fire too: unlit, textured, never baked.
                let mesh = if is_fire(name) {
                    to_mesh(buf)
                } else {
                    to_mesh(buf)
                        .with_inserted_attribute(
                            Mesh::ATTRIBUTE_UV_1,
                            vec![UNBAKED; buf.positions.len()],
                        )
                        .with_inserted_attribute(
                            Mesh::ATTRIBUTE_COLOR,
                            vec![UNBAKED_BEFORE; buf.positions.len()],
                        )
                };
                let image = (name != FLAME).then(|| texture(assets, name));
                (name.clone(), mesh, image, cut.contains(name))
            })
            .collect()
    };
    // Each building's rooms, apart: they take the room's own share of the
    // sky, which its doors decide (`sun-shadows` decision 7).
    let rooms: Vec<(usize, String, Mesh, Option<Handle<Image>>)> = {
        let assets = world.resource::<AssetServer>();
        laid.rooms
            .iter()
            .enumerate()
            .flat_map(|(b, meshes)| {
                meshes.iter().map(move |(name, buf)| {
                    // A flame is drawn unlit, warm, and is no texture
                    // (decision 7a).
                    let image = (name != FLAME).then(|| texture(assets, name));
                    (b, name.clone(), to_mesh(buf), image)
                })
            })
            .collect()
    };
    let root = world
        .spawn((
            Name::new(format!("Town: {}", laid.name)),
            TownRoot,
            LitByField,
            LitLikeTerrain,
            Transform::from_translation(centre),
            Visibility::default(),
        ))
        .id();
    let pieces = parts
        .into_iter()
        .map(|(name, mesh, image, cut)| (None, name, mesh, image, cut))
        .chain(
            rooms
                .into_iter()
                .map(|(b, name, mesh, image)| (Some(b), name, mesh, image, false)),
        );
    for (room, name, mesh, image, cut) in pieces {
        let flame = is_fire(&name);
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = piece_material(world, &name, image, cut);
        let mut child = world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()));
        if flame {
            child.insert(TownFlame);
        }
        if room.is_none() && !flame {
            child.insert(BakedField::default());
        }
        if let Some(building) = room.filter(|_| !flame) {
            child.insert(RoomLights(
                laid.lights.get(building).cloned().unwrap_or_default(),
            ));
            child.insert((
                TownRoom {
                    site: laid.site,
                    building,
                },
                SkyShare {
                    sky: ROOM_SKY_SHUT,
                    bounce: ROOM_BOUNCE,
                },
            ));
        }
        let child = child.id();
        world.entity_mut(root).add_child(child);
    }
    let casting = laid.casting.clone().unwrap_or_else(|| {
        let dressing_cascades = world
            .get_resource::<TownAssets>()
            .map_or(crate::planet::shadow::CASCADE_COUNT, |a| {
                a.draw.dressing_cascades
            });
        std::sync::Arc::new(casting(laid, dressing_cascades))
    });
    let mut casters =
        world.get_resource_or_insert_with(crate::planet::shadow::TownCasters::default);
    casters.0.retain(|(site, _)| *site != laid.site);
    casters.0.push((laid.site, casting));
    root
}

/// What a town casts into the sun's cascades (`sun-shadows` task 5.1): every
/// triangle of its outside and its rooms, a floor shading the room under it,
/// and not its doors, which swing, nor what is cut out (a net), which would
/// cast as a solid sheet, nor its fire ([`is_fire`]), which is the light.
///
/// Laid out in chunks of [`CASTER_CHUNK_M`] by where each triangle stands,
/// each with its bounds, so a cascade draws only the chunks its box holds
/// (`crab-breeze-lessons` rank 5). The dressing's triangles are chunked
/// apart and cast into the finest `dressing_cascades` only. Every triangle
/// is kept whole and drawn once.
pub fn casting(laid: &Laid, dressing_cascades: usize) -> TownCasting {
    let cut = cut_textures();
    let all = crate::planet::shadow::CASCADE_COUNT as u8;
    let prop_cascades = dressing_cascades.min(all as usize) as u8;
    // Each triangle, and how many cascades it casts into.
    let mut triangles: Vec<([[f32; 3]; 3], u8)> = Vec::new();
    for (name, buf) in laid
        .meshes
        .iter()
        .filter(|(name, _)| !cut.contains(*name) && !is_fire(name))
    {
        let props = laid.props.get(name).copied();
        for (i, t) in buf.positions.chunks_exact(3).enumerate() {
            let prop = props.is_some_and(|(from, to)| (from..to).contains(&(i * 3)));
            triangles.push(([t[0], t[1], t[2]], if prop { prop_cascades } else { all }));
        }
    }
    for room in &laid.rooms {
        for (_, buf) in room.iter().filter(|(name, _)| !is_fire(name)) {
            for t in buf.positions.chunks_exact(3) {
                triangles.push(([t[0], t[1], t[2]], all));
            }
        }
    }
    chunked(triangles)
}

/// What a player's plot casts (`player-building` design 9): every triangle
/// of its meshes but its flames and what is cut out, into every cascade,
/// chunked as a town's.
pub fn casting_of(meshes: &Meshes) -> TownCasting {
    let cut = cut_textures();
    let all = crate::planet::shadow::CASCADE_COUNT as u8;
    let triangles = meshes
        .iter()
        .filter(|(name, _)| !cut.contains(*name) && !is_fire(name))
        .flat_map(|(_, buf)| buf.positions.chunks_exact(3))
        .map(|t| ([t[0], t[1], t[2]], all))
        .collect();
    chunked(triangles)
}

/// Triangles, each with how many cascades it casts into, laid out in
/// chunks of [`CASTER_CHUNK_M`] with their bounds.
fn chunked(triangles: Vec<([[f32; 3]; 3], u8)>) -> TownCasting {
    // By chunk: its cascades, then the cell its centroid is in. A BTreeMap,
    // so the order is the same on every run.
    type Triangle = [[f32; 3]; 3];
    let mut by_chunk: BTreeMap<(u8, [i32; 3]), Vec<Triangle>> = BTreeMap::new();
    for (t, cascades) in triangles {
        let centre = (Vec3::from(t[0]) + Vec3::from(t[1]) + Vec3::from(t[2])) / 3.0;
        let cell = (centre / CASTER_CHUNK_M).floor().as_ivec3().to_array();
        by_chunk.entry((cascades, cell)).or_default().push(t);
    }
    let mut out = TownCasting::default();
    for ((cascades, _), tris) in by_chunk {
        let first = out.positions.len() as u32;
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for t in &tris {
            for v in t {
                low = low.min(Vec3::from(*v));
                high = high.max(Vec3::from(*v));
                out.positions.push(*v);
            }
        }
        out.chunks.push(CasterChunk {
            low,
            high,
            first,
            count: out.positions.len() as u32 - first,
            cascades,
        });
    }
    out
}

/// How wide a town's caster chunk is, metres (`crab-breeze-lessons` rank 5):
/// about the finest cascade's box, so it culls whole chunks there.
pub const CASTER_CHUNK_M: f32 = 16.0;

/// The pieces' name for a flame (`pbd_core::settlement::pieces`), which is
/// drawn unlit in [`FLAME_RGB`] and casts nothing.
pub const FLAME: &str = "flame";
/// A flame's colour, linear: between the terrain's lantern fire at its root
/// and at its tip (`planet_surface.wgsl`), kept under the tonemapper's
/// shoulder, which took a brighter or paler flame to a cream cone rather
/// than a fire.
pub const FLAME_RGB: [f32; 3] = [0.92, 0.46, 0.12];

/// Whether the pieces' mesh `name` is fire: a flame, or a forge's coals or
/// flame body (`townsfolk` design 26b). Fire is drawn unlit, never baked,
/// and casts nothing; the light it gives is a lamp in the field.
pub fn is_fire(name: &str) -> bool {
    name == FLAME || name == smithy::EMBERS || name == smithy::FORGEFIRE
}

/// The share of the sky a room takes with a door of its building open, and
/// with all of them shut (`sun-shadows` decision 7): round the day a room is
/// about a quarter as bright as the street, as the mockup's rooms are.
pub const ROOM_SKY_OPEN: f32 = 0.3;
pub const ROOM_SKY_SHUT: f32 = 0.2;
/// How much of the sun bounces round a room, times `field_lit.wgsl`'s
/// `ROOM_BOUNCE`.
pub const ROOM_BOUNCE: f32 = 0.0;

/// The rooms' share of the sky, open and shut, where a launch sets it
/// (`--room-sky`): for tuning against the captures without a rebuild.
#[derive(Resource, Clone, Copy, Debug)]
pub struct RoomSky {
    pub open: f32,
    pub shut: f32,
    pub bounce: f32,
}

impl Default for RoomSky {
    fn default() -> Self {
        Self {
            open: ROOM_SKY_OPEN,
            shut: ROOM_SKY_SHUT,
            bounce: ROOM_BOUNCE,
        }
    }
}

/// A mesh of a building's rooms: its index in the walker's [`Structures`].
#[derive(Component, Clone, Copy, Debug)]
pub struct TownRoom {
    /// Its town's site, and its building's number there.
    pub site: u32,
    pub building: usize,
}

/// A room takes more of the sky while a door of its building stands open.
pub fn rooms_follow_doors(
    structures: Option<Res<Structures>>,
    towns: Option<Res<Towns>>,
    sky: Option<Res<RoomSky>>,
    mut rooms: Query<(&TownRoom, &mut SkyShare)>,
) {
    let Some(structures) = structures else {
        return;
    };
    let sky = sky.map(|s| *s).unwrap_or_default();
    for (room, mut share) in &mut rooms {
        let open = towns
            .as_ref()
            .and_then(|t| t.index(room.site, room.building))
            .and_then(|i| structures.0.get(i))
            .is_some_and(|b| b.doors.iter().any(|d| d.open));
        let want = SkyShare {
            sky: if open { sky.open } else { sky.shut },
            bounce: sky.bounce,
        };
        if *share != want {
            *share = want;
        }
    }
}

/// Keep each town on the planet as its render frame moves.
fn follow_frame(frame: Res<PlanetRenderFrame>, mut roots: Query<&mut Transform, With<TownRoot>>) {
    let centre = frame.center.as_vec3();
    for mut t in &mut roots {
        if t.translation != centre {
            t.translation = centre;
        }
    }
}

/// The towns.
pub struct TownsPlugin;

impl Plugin for TownsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(TownAssets::load())
            .init_resource::<Towns>()
            .add_systems(
                Update,
                (
                    build_towns,
                    stand_in_range,
                    follow_frame,
                    use_doors,
                    swing_doors,
                    rooms_follow_doors,
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                offer_doors
                    .in_set(crate::interact::InteractSet::Offer)
                    .run_if(resource_exists::<crate::interact::Interact>),
            );
    }
}

#[cfg(test)]
mod tests;
