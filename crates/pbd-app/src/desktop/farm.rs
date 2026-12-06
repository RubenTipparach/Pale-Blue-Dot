//! Farming in play (`farming-and-smelting` decisions 2 to 5): the interact
//! key's verbs on the ground, planting from the right button, and the crops
//! and forges drawn.
//!
//! The rules are the core's (`pbd_core::farming`, `pbd_core::station`). What
//! is here is which cell the eye is on, the durable writes, and the meshes.
//!
//! The interact key (`F`, `pbd_app::interact`) on what the eye ray meets
//! ([`farm_act`], one decision for the key and its prompt):
//! - a station block opens its panel (`super::forge`);
//! - a ripe crop is harvested; an unripe one says what it is and how long;
//! - a wild plant is picked;
//! - with the shovel in hand, a grass, dirt, soil or sand top is tilled, and
//!   a grassy one turns up a seed.
//!
//! A crop or a wild plant is found by its own shape ([`plant_on_ray`]), not
//! only by the cell under it, so aiming at its leaves finds it.

use super::digging::{self, Aim, Edited, Hands, apply_edit};
use super::menu::Screen;
use bevy::prelude::*;
use pbd_app::config::{FarmConfig, Recipes};
use pbd_app::drops::Drops;
use pbd_app::field_light::{Faded, LitByField, LitLikeTerrain};
use pbd_app::hotbar::{Gained, How, Planted};
use pbd_app::interact::{Act, Interact, Offer, Reader};
use pbd_app::planet::{PlanetContact, PlanetFine, planet_radius};
use pbd_app::saves::WorldSave;
use pbd_app::ui_kit::Localized;
use pbd_core::column;
use pbd_core::farming::water::{Fill, Vessel};
use pbd_core::farming::{
    self, Climate, Crop, PLOT_KIND, PLOT_SCHEMA, Picked, Plot, Stage, WILD_KIND, WILD_SCHEMA,
};
use pbd_core::goods::Good;
use pbd_core::inventory::{Item, Tool};
use pbd_core::locale::{tr, tr_with};
use pbd_core::records::Record as StoredRecord;
use pbd_core::station::{self, STATION_KIND, StationState};
use pbd_core::terrain::Material;
use std::collections::HashMap;

/// A line under the crosshair: what the last use did or why it did not.
#[derive(Resource, Default)]
pub struct FarmNote {
    pub text: String,
    /// Wall seconds (`Time::elapsed`) it goes at.
    until_s: f32,
}

impl FarmNote {
    pub fn say(&mut self, now_s: f32, text: impl Into<String>) {
        self.text = text.into().to_uppercase();
        self.until_s = now_s + 3.0;
        info!("farm: {}", self.text);
    }

    /// Say it for `seconds` rather than the farm's three.
    pub fn say_for(&mut self, now_s: f32, text: impl Into<String>, seconds: f32) {
        self.text = text.into().to_uppercase();
        self.until_s = now_s + seconds;
    }
}

/// The station whose panel is open: its cell and layer.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct StationAt(pub Option<(u32, u16)>);

/// The note's text node.
#[derive(Component)]
pub struct NoteText;

/// A cell's direction from the planet's centre, by its record.
fn direction_of(fine: &PlanetFine, record: usize) -> Option<Vec3> {
    let cell = fine.set.finest_records().get(record)?;
    Vec3::from_slice(&cell.direction_height[..3]).try_normalize()
}

/// The biome's climate of a cell whose ground is at `layer`: what the wild
/// plants, the soil's drying and the regrown plants read.
pub fn climate_at(fine: &PlanetFine, cell: u32, layer: usize) -> Option<Climate> {
    place_at(fine, cell, layer).and_then(|p| p.biome)
}

/// What grows on a cell whose ground is at `layer` (`crop-climate`): the
/// one rule the planting check and the seed finds read.
pub fn place_at(fine: &PlanetFine, cell: u32, layer: usize) -> Option<farming::Place> {
    let record = digging::record_of(fine, cell)?;
    let direction = direction_of(fine, record)?;
    let height = column::layer_altitude(layer) + 1.0;
    Some(farming::Place::at(
        pbd_app::planet::terrain_config(),
        direction,
        height,
    ))
}

/// A cell's place, or nowhere (nothing grows) off the fine set.
fn place_or_none(fine: &PlanetFine, cell: u32, layer: usize) -> farming::Place {
    place_at(fine, cell, layer).unwrap_or(farming::Place::NOWHERE)
}

/// What a plot on `cell` with its ground at `layer` is read with: its
/// climate and the world's `crop_water` time (`crop-water` design 1, 7).
pub fn soil_at(fine: &PlanetFine, save: &WorldSave, cell: u32, layer: usize) -> farming::Soil {
    farming::Soil {
        climate: climate_at(fine, cell, layer),
        since_s: save.crop_water_since(),
    }
}

/// A crop's stage at `now_s`, read with its cell's soil.
pub fn stage_of(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &FarmConfig,
    cell: u32,
    plot: &Plot,
    now_s: f64,
) -> Stage {
    plot.stage(
        &farm.0,
        soil_at(fine, save, cell, usize::from(plot.layer)),
        now_s,
    )
    .unwrap_or(Stage::Sown)
}

/// A cell's plot record, read.
pub fn plot_at(save: &WorldSave, cell: u32) -> Option<Plot> {
    save.records.get(PLOT_KIND, u64::from(cell))?.read()
}

/// The crop growing on `cell`, if its plot holds one and its ground is still
/// tilled soil with air over it (decision 4).
pub fn live_crop(fine: &PlanetFine, save: &WorldSave, cell: u32) -> Option<(Plot, Crop)> {
    let plot = plot_at(save, cell)?;
    let crop = plot.crop()?;
    let layer = usize::from(plot.layer);
    let ground = digging::material_of(fine, save, (cell, layer))?;
    let over = digging::material_of(fine, save, (cell, layer + 1))?;
    (ground == Material::Tilled && over == Material::Air).then_some((plot, crop))
}

pub(super) fn plot_record(cell: u32, plot: &Plot) -> StoredRecord {
    StoredRecord::of(PLOT_KIND, u64::from(cell), PLOT_SCHEMA, plot)
}

/// Plant the seed in the selected slot on the tilled soil at `cell`/`layer`
/// (decision 3). Refused, with a note, where the ground is not bare tilled
/// soil or the climate does not suit.
pub fn plant(
    world: &mut Edited,
    cell: u32,
    layer: usize,
    seed: pbd_core::goods::Good,
    note: &mut FarmNote,
    wall_s: f32,
    planted: &mut MessageWriter<Planted>,
) -> bool {
    let Some(crop) = Crop::of_seed(seed) else {
        return false;
    };
    let slot = world.slots.0.selected();
    // A joined game asks the host: the plot comes back as its record and
    // the slots as the server holds them (`multiplayer` design 26).
    if world.save.joined() {
        world
            .save
            .send_request(pbd_core::net::protocol::Request::Plant {
                cell,
                layer: layer as u16,
                slot: slot as u8,
            });
        return true;
    }
    use pbd_core::net::protocol::Refusal;
    let moved =
        match world
            .save
            .decide_plant((cell, layer as u16, slot), world.now_s, &world.slots.0)
        {
            Ok(moved) => moved,
            Err(Refusal::NotTilled) => {
                note.say(wall_s, tr("farm.seeds_need_tilled"));
                return false;
            }
            Err(Refusal::Growing) => {
                note.say(wall_s, tr("farm.already_growing"));
                return false;
            }
            Err(Refusal::Climate) => {
                note.say(
                    wall_s,
                    tr_with("farm.wrong_climate", &[("climates", &climates_of(crop))]),
                );
                return false;
            }
            Err(refusal) => {
                error!("plant BLOCKED: {refusal:?}");
                return false;
            }
        };
    world.slots.0 = moved;
    planted.write(Planted { crop });
    note.say(
        wall_s,
        tr_with("farm.planted", &[("crop", &crop.row().name())]),
    );
    true
}

/// The climates a crop grows in, as the refusal names them: "hot",
/// "cold or temperate".
pub fn climates_of(crop: Crop) -> String {
    climates_list(crop.row().climates)
}

/// Climates as a note says them: "hot", "cold or temperate".
pub fn climates_list(climates: &[Climate]) -> String {
    climates
        .iter()
        .map(|c| c.name().to_string())
        .reduce(|a, b| tr_with("farm.climate_or", &[("a", &a), ("b", &b)]).to_string())
        .unwrap_or_default()
}

/// The biome of a cell whose ground is at `layer`.
pub fn biome_at_cell(
    fine: &PlanetFine,
    cell: u32,
    layer: usize,
) -> Option<pbd_core::planet_gen::Biome> {
    let record = digging::record_of(fine, cell)?;
    let direction = direction_of(fine, record)?;
    let height = column::layer_altitude(layer) + 1.0;
    Some(pbd_core::planet_gen::biome_at(
        pbd_app::planet::terrain_config(),
        direction,
        height,
    ))
}

/// Whether `plant` would take on `block` by the server's own rule
/// (`regrow::accept::takes`), asked without planting: nothing growing or
/// standing there (`tree` the generated tree), its ground, its climate.
pub fn propagule_takes(
    fine: &PlanetFine,
    save: &WorldSave,
    plant: pbd_core::regrow::Plant,
    (cell, layer): (u32, usize),
    tree: bool,
    axe_logs: u16,
) -> Result<(), pbd_core::regrow::accept::Refused> {
    use pbd_core::regrow::accept::Refused;
    let (Some(ground), Some(over)) = (
        digging::material_of(fine, save, (cell, layer)),
        digging::material_of(fine, save, (cell, layer + 1)),
    ) else {
        return Err(Refused::Ground(plant.row().ground));
    };
    let occupied = tree
        || plot_at(save, cell).is_some_and(|p| p.crop().is_some())
        || save
            .records
            .get(pbd_core::saplings::SAPLING_KIND, u64::from(cell))
            .and_then(|r| r.read::<pbd_core::saplings::Sapling>())
            .is_some_and(|s| s.growing())
        || save.planted(cell).is_some_and(|p| p.stands(axe_logs));
    pbd_core::regrow::accept::takes(plant, ground, over, climate_at(fine, cell, layer), occupied)
}

/// The tilled soil the eye is on where a seed would be sown: tilled, air
/// over it, nothing growing (`crop-watering` 5).
fn sow_on(
    fine: &PlanetFine,
    save: &WorldSave,
    aim: Option<&pbd_core::aim::Target>,
) -> Option<(u32, usize)> {
    let t = aim?;
    let (cell, layer) = (t.dig.cell, t.dig.layer);
    (digging::material_of(fine, save, (cell, layer)) == Some(Material::Tilled)
        && digging::material_of(fine, save, (cell, layer + 1)) == Some(Material::Air)
        && live_crop(fine, save, cell).is_none())
    .then_some((cell, layer))
}

/// Whether the selected slot holds a sapling.
fn holds_sapling(slots: Option<&super::slots::Hotbar>) -> bool {
    slots.and_then(|s| s.0.held()).map(|s| s.item) == Some(Item::Good(Good::SAPLING))
}

/// Whether the held sapling would take where the eye is: the ground of a
/// felled tree with air over it and no sapling growing, by the server's own
/// rule (`saplings::accept::plant`), asked without planting.
fn sapling_takes(
    fine: &PlanetFine,
    save: &WorldSave,
    slots: &pbd_core::inventory::Slots,
    aim: Option<&pbd_core::aim::Target>,
    axe_logs: u16,
    now_s: f64,
) -> bool {
    use pbd_core::saplings::{SAPLING_KIND, Sapling};
    let Some(t) = aim else {
        return false;
    };
    let (cell, layer) = (t.dig.cell, t.dig.layer);
    let (Some(ground), Some(over)) = (
        digging::material_of(fine, save, (cell, layer)),
        digging::material_of(fine, save, (cell, layer + 1)),
    ) else {
        return false;
    };
    let felled = save
        .records
        .get(pbd_core::gather::TREE_KIND, u64::from(cell))
        .and_then(|r| r.read::<pbd_core::gather::TreeTaken>())
        .is_some_and(|taken| taken.logs >= axe_logs);
    let growing = save
        .records
        .get(SAPLING_KIND, u64::from(cell))
        .and_then(|r| r.read::<Sapling>())
        .is_some_and(|s| s.growing());
    pbd_core::saplings::accept::plant(
        ground,
        over,
        felled,
        growing,
        slots,
        slots.selected(),
        layer as u16,
        now_s,
    )
    .is_ok()
}

/// The seed in the selected slot, if it is one.
fn held_seed(slots: Option<&super::slots::Hotbar>) -> Option<Good> {
    match slots?.0.held().map(|s| s.item) {
        Some(Item::Good(good)) if Crop::of_seed(good).is_some() => Some(good),
        _ => None,
    }
}

/// Whether the selected slot holds a bucket or a watering can of fresh
/// water.
fn holds_water(slots: Option<&super::slots::Hotbar>) -> bool {
    held_vessel(slots).is_some_and(|(_, fill)| fill == Fill::Fresh)
}

/// The vessel in the selected slot, a bucket (full, empty or of sea water)
/// or a watering can (full or empty), if one is (`crop-water` design 11
/// and 12).
fn held_vessel(slots: Option<&super::slots::Hotbar>) -> Option<(Vessel, Fill)> {
    Vessel::in_item(slots?.0.held().map(|s| s.item))
}

/// What an empty vessel says on F: "The bucket is empty", "The can is
/// empty".
fn empty_line(vessel: Vessel) -> Localized {
    match vessel {
        Vessel::Bucket => tr("farm.bucket_empty"),
        Vessel::Can => tr("farm.can_empty"),
    }
}

/// The Water prompt's line for the vessel in hand (`crop-water` design 11
/// and 12): the waterings a full one holds, or why it will not water.
fn bucket_line((vessel, fill): (Vessel, Fill), save: &WorldSave, farm: &FarmConfig) -> Localized {
    match fill {
        Fill::Empty => empty_line(vessel),
        Fill::Sea => tr("farm.salt_water"),
        Fill::Fresh => {
            let all = vessel.waterings(&farm.0);
            let sips = vessel.sips(pbd_app::survival::rules().drinks.bucket.sips);
            let left =
                pbd_app::survival::places::vessel_used(save, vessel).waterings_left(sips, all);
            tr_with("farm.waterings_left", &[("left", &left), ("all", &all)])
        }
    }
}

/// Clear a cell's crop after its soil was dug out from under it.
pub fn uproot(save: &mut WorldSave, slots: &pbd_core::inventory::Slots, cell: u32) {
    if let Some(plot) = plot_at(save, cell).filter(|p| p.crop.is_some()) {
        let bare = Plot::bare(plot.layer);
        save.store_with_hands(plot_record(cell, &bare), PLOT_SCHEMA, slots);
        info!("uprooted the crop on cell {cell}");
    }
}

/// The wild plant on `cell`, if one grows there and has not been picked
/// (decision 14): a derived plant on a grassy top with air over it.
pub fn wild_at(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &FarmConfig,
    cell: u32,
    layer: usize,
    now_s: f64,
) -> Option<Crop> {
    let top = digging::material_of(fine, save, (cell, layer))?;
    let over = digging::material_of(fine, save, (cell, layer + 1))?;
    if !farming::sprouts_seed(top) || over != Material::Air {
        return None;
    }
    if wild_picked(save, cell, now_s) {
        return None;
    }
    // No wild plant shares a tree's cell (`farming-and-smelting`, "No wild
    // plant in a tree's cell").
    if digging::record_of(fine, cell).is_some_and(|r| grows_tree(&fine.set.finest_records()[r])) {
        return None;
    }
    farm.0
        .wild_crop(save.identity.seed, cell, climate_at(fine, cell, layer))
}

/// Whether the wild plant on `cell` stands picked at world second `now_s`:
/// picked, and not yet grown back (`playtest-fixes-2026-11-25` 3). It
/// grows back as a new one comes up: the bush fades in.
pub fn wild_picked(save: &WorldSave, cell: u32, now_s: f64) -> bool {
    save.records
        .get(WILD_KIND, u64::from(cell))
        .is_some_and(|r| r.read::<Picked>().is_none_or(|p| !p.grown_back(now_s)))
}

/// Whether a cell's record grows a tree, by the foliage pass's own rule.
fn grows_tree(record: &pbd_app::planet::GpuCell) -> bool {
    pbd_core::flora::grows_tree(
        &pbd_app::planet::terrain_config().trees,
        record.spare[0],
        record.metadata[1],
    )
}

/// Pick a wild plant: its seeds and one of its produce, and a record that it
/// is picked, in one line.
#[allow(clippy::too_many_arguments)]
fn pick(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    farm: &FarmConfig,
    cell: u32,
    crop: Crop,
    now_s: f64,
    note: &mut FarmNote,
    wall_s: f32,
    gained: &mut MessageWriter<Gained>,
) {
    let row = crop.row();
    let seeds = farm.0.wild_seeds;
    let mut moved = slots.0.clone();
    if moved.give(Item::Good(row.seed), seeds) + moved.give(Item::Good(row.produce), 1) > 0 {
        note.say(wall_s, tr("farm.no_room"));
        return;
    }
    let record = StoredRecord::of(
        WILD_KIND,
        u64::from(cell),
        WILD_SCHEMA,
        &Picked { picked_s: now_s },
    );
    if !save.store_with_hands(record, WILD_SCHEMA, &moved) {
        error!("pick BLOCKED: the save did not accept it");
        return;
    }
    slots.0 = moved;
    gained.write(Gained {
        item: Item::Good(row.seed),
        count: seeds,
        how: How::Picked,
    });
    gained.write(Gained {
        item: Item::Good(row.produce),
        count: 1,
        how: How::Picked,
    });
    note.say(
        wall_s,
        tr_with(
            "farm.picked_wild",
            &[("crop", &row.name()), ("seeds", &seeds)],
        ),
    );
}

/// Take a piece of the ground clutter by hand (`gather-by-hand`): its goods
/// into the hands and the cell's `clutter` record, in one line.
#[allow(clippy::too_many_arguments)]
pub fn gather(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    key: u32,
    kind: pbd_core::scatter::Kind,
    day: f64,
    note: &mut FarmNote,
    wall_s: f32,
    gained: &mut MessageWriter<Gained>,
) -> bool {
    use pbd_core::scatter::{CLUTTER_KIND, CLUTTER_SCHEMA};
    let (code, count) = kind.gives();
    let Some(good) = pbd_core::goods::Good::by_code(code) else {
        return false;
    };
    let mut taken = pbd_app::clutter::taken_at(save, key);
    if !taken.take(kind, day) {
        return false;
    }
    let mut moved = slots.0.clone();
    if moved.give(Item::Good(good), count) > 0 {
        note.say(wall_s, tr("farm.no_room"));
        return false;
    }
    let record = StoredRecord::of(CLUTTER_KIND, u64::from(key), CLUTTER_SCHEMA, &taken);
    if !save.store_with_hands(record, CLUTTER_SCHEMA, &moved) {
        error!("gather BLOCKED: the save did not accept it");
        return false;
    }
    slots.0 = moved;
    gained.write(Gained {
        item: Item::Good(good),
        count,
        how: How::Gathered,
    });
    info!("gathered {kind:?} at cell {key}: +{count} {code}");
    true
}

/// Whether a block may be placed into `cell`/`layer`: not into the air a
/// growing crop stands in.
pub fn crop_in_the_way(fine: &PlanetFine, save: &WorldSave, cell: u32, layer: usize) -> bool {
    live_crop(fine, save, cell).is_some_and(|(plot, _)| usize::from(plot.layer) + 1 == layer)
}

/// A station's record, read; an empty queue where it has none.
pub fn station_state(
    save: &WorldSave,
    cell: u32,
    layer: u16,
    row: &station::StationRow,
) -> StationState {
    save.records
        .get(STATION_KIND, station::record_id(cell, layer))
        .and_then(|r| r.read::<StationState>())
        .filter(|s| s.station == row.code)
        .unwrap_or_else(|| StationState::new(row))
}

/// The radius and height of a sown crop's three clumps, m: what the eye
/// ray finds it by. Its height is the stage's own (`crop_shape`).
const CROP_SHAPE_M: (f32, f32) = (0.9, 1.1);

/// The shape the eye ray finds a crop by at `stage`: as tall as the
/// stage's sprite stands on its 1.1 m card (the tallest opaque row of the
/// crops' stage sprites, measured 2026-11-29: 0.22, 0.38, 0.72 and 0.94
/// of the card), so a sprout is not picked by a ray passing well over it
/// on its way to the ground beyond.
pub fn crop_shape(stage: Stage) -> (f32, f32) {
    let (radius, full) = CROP_SHAPE_M;
    let height = match stage {
        Stage::Sown => 0.25,
        Stage::Sprout => 0.45,
        Stage::Growing => 0.8,
        Stage::Ripe => full,
        Stage::Withered => 0.6,
    };
    (radius, height)
}
/// The same for a wild plant's one bush.
const WILD_SHAPE_M: (f32, f32) = (0.55, 0.95);

/// Where along the ray `eye + look * t` (look a unit vector) it first meets
/// an upright cylinder standing on `base` along `up`, through its side or
/// its top, within `reach`.
pub fn ray_meets_upright(
    eye: Vec3,
    look: Vec3,
    base: Vec3,
    up: Vec3,
    (radius, height): (f32, f32),
    reach: f32,
) -> Option<f32> {
    let rel = eye - base;
    let across = |t: f32| {
        let p = rel + look * t;
        (p - up * p.dot(up)).length()
    };
    let mut best: Option<f32> = None;
    let mut take = |t: f32| {
        if (0.0..=reach).contains(&t) && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    // The side.
    let d_across = look - up * look.dot(up);
    let p_across = rel - up * rel.dot(up);
    let a = d_across.length_squared();
    if a > 1e-6 {
        let b = 2.0 * p_across.dot(d_across);
        let c = p_across.length_squared() - radius * radius;
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            for t in [
                (-b - disc.sqrt()) / (2.0 * a),
                (-b + disc.sqrt()) / (2.0 * a),
            ] {
                let h = (rel + look * t).dot(up);
                if (0.0..=height).contains(&h) {
                    take(t);
                }
            }
        }
    }
    // The top, looked down onto.
    let down = look.dot(up);
    if down.abs() > 1e-6 {
        let t = (height - rel.dot(up)) / down;
        if across(t) <= radius {
            take(t);
        }
    }
    best
}

/// A crop or wild plant the eye ray meets by its own shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantHit {
    pub cell: u32,
    /// The layer its ground is.
    pub layer: usize,
    /// How far along the ray, m.
    pub distance: f32,
}

/// The nearest sown crop or wild plant the eye ray meets within reach, by
/// its own shape (the clumps or the bush), so aiming at its leaves finds it
/// rather than the ground behind.
pub fn plant_on_ray(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &FarmConfig,
    eye: Vec3,
    look: Vec3,
    now_s: f64,
) -> Option<PlantHit> {
    let reach = pbd_core::aim::REACH_M;
    let look = look.normalize_or_zero();
    let mut best: Option<PlantHit> = None;
    let mut take = |hit: PlantHit| {
        if best.is_none_or(|b| hit.distance < b.distance) {
            best = Some(hit);
        }
    };
    let toward = eye.normalize_or(Vec3::Y);
    let near = ((reach + 2.0) / planet_radius()).cos();
    let mut sown = std::collections::HashSet::new();
    for record in save.records.of_kind(PLOT_KIND) {
        let cell = record.id as u32;
        // Out of reach first: a plot off the fine set or past the reach is
        // passed by both loops alike, so its crop need not be read (run 9).
        let Some(index) = digging::record_of(fine, cell) else {
            continue;
        };
        let Some(up) = direction_of(fine, index) else {
            continue;
        };
        if up.dot(toward) < near {
            continue;
        }
        let Some((plot, crop)) = live_crop(fine, save, cell) else {
            continue;
        };
        sown.insert(cell);
        let layer = usize::from(plot.layer);
        let base = up * (planet_radius() + column::layer_altitude(layer) + 1.0);
        let stage = stage_of(fine, save, farm, cell, &plot, now_s);
        let _ = crop;
        if let Some(distance) = ray_meets_upright(eye, look, base, up, crop_shape(stage), reach) {
            take(PlantHit {
                cell,
                layer,
                distance,
            });
        }
    }
    let records = fine.set.finest_records();
    for index in fine.set.finest_near(toward, reach + 2.0) {
        let record = &records[index];
        let up = Vec3::from_slice(&record.direction_height[..3]);
        if up.dot(toward) < near * up.length() {
            continue;
        }
        let cell = record.key();
        if sown.contains(&cell) {
            continue;
        }
        let Some(column) = fine.set.columns.column(index) else {
            continue;
        };
        let Some(top) = column.surface() else {
            continue;
        };
        if !farming::sprouts_seed(column.material(top)) || column.material(top + 1) != Material::Air
        {
            continue;
        }
        let up = up.normalize_or(Vec3::Y);
        let base = up * (planet_radius() + column::layer_altitude(top) + 1.0);
        let Some(distance) = ray_meets_upright(eye, look, base, up, WILD_SHAPE_M, reach) else {
            continue;
        };
        if wild_at(fine, save, farm, cell, top, now_s).is_some() {
            take(PlantHit {
                cell,
                layer: top,
                distance,
            });
        }
    }
    best
}

/// What the interact key does on the farm: one decision, read by the key
/// ([`use_key`]) and by its prompt ([`offer`]).
#[derive(Clone, Debug)]
pub enum FarmAct {
    /// Open a station's panel.
    Open {
        cell: u32,
        layer: usize,
        row: &'static station::StationRow,
    },
    /// A sown crop: harvest it if ripe (or clear it if withered), else say
    /// how long or that it needs water.
    Crop {
        cell: u32,
        plot: Plot,
        crop: Crop,
        /// Ripe or withered: F takes it.
        ripe: bool,
        growth: farming::Growth,
    },
    /// Pick a wild plant.
    Wild { cell: u32, crop: Crop },
    /// Take a piece of the ground clutter (`gather-by-hand`).
    Gather {
        key: u32,
        kind: pbd_core::scatter::Kind,
    },
    /// Till the top with the shovel.
    Till {
        cell: u32,
        layer: usize,
        material: Material,
    },
}

impl FarmAct {
    /// Its row of `interact::ACTS` and what it is done to.
    pub fn offer(&self) -> Offer {
        match *self {
            // The still is survival's to use, not a panel to open
            // (`survival-mode` design 15, 18).
            FarmAct::Open { row, .. } if row.material == Some(Material::Still) => {
                Offer::new(Act::UseStill, row.name())
            }
            FarmAct::Open { row, .. } => Offer::new(Act::Open, row.name()),
            FarmAct::Crop { crop, growth, .. } if growth.stage == Stage::Withered => Offer::new(
                Act::Clear,
                tr_with("farm.withered", &[("crop", &crop.row().name())]),
            ),
            FarmAct::Crop {
                crop,
                ripe: false,
                growth:
                    farming::Growth {
                        hours_left: Some(hours),
                        ..
                    },
                ..
            } => Offer::new(Act::Check, crop.row().name()).with_detail(dry_line(hours)),
            FarmAct::Crop { crop, ripe, .. } => Offer::new(
                if ripe { Act::Harvest } else { Act::Check },
                crop.row().name(),
            ),
            FarmAct::Wild { crop, .. } => Offer::new(Act::PickWild, crop.row().name()),
            FarmAct::Gather { kind, .. } => {
                let (code, _) = kind.gives();
                Offer::new(
                    Act::Gather,
                    pbd_core::goods::Good::by_code(code)
                        .map_or_else(|| Localized::verbatim(code), |g| g.name()),
                )
            }
            FarmAct::Till { material, .. } => Offer::new(
                Act::Till,
                match material {
                    Material::Grass | Material::DryGrass | Material::JungleGrass => {
                        tr("block.grass.name")
                    }
                    Material::Dirt => tr("block.dirt.name"),
                    Material::Sand | Material::DesertSand => tr("block.sand.name"),
                    _ => tr("block.soil.name"),
                },
            ),
        }
    }
}

/// A dry crop's state line (`crop-water` design 5): "Needs water  20h left".
pub fn dry_line(hours: u32) -> Localized {
    Localized::verbatim(format!(
        "{}  {}",
        tr("farm.needs_water"),
        tr_with("farm.hours_left", &[("hours", &hours)])
    ))
}

/// What F does on the farm with the eye on `aim`, a plant met by its shape
/// `plant`, a piece of ground clutter `clutter`, and `shovel` in hand: a
/// station the ray meets first, then the plant (a crop, then a wild one) the
/// ray meets before the ground, then the clutter it meets before the ground
/// (`gather-by-hand`), then a crop or wild plant on the cell the ray lands
/// in, then tilling it.
#[allow(clippy::too_many_arguments)]
pub fn farm_act(
    fine: &PlanetFine,
    save: &WorldSave,
    farm: &FarmConfig,
    aim: Option<&pbd_core::aim::Target>,
    plant: Option<PlantHit>,
    clutter: Option<pbd_app::clutter::ClutterHit>,
    shovel: bool,
    now_s: f64,
    axe_logs: u16,
) -> Option<FarmAct> {
    let crop_on = |cell: u32, layer: usize| {
        live_crop(fine, save, cell)
            .filter(|(p, _)| usize::from(p.layer) == layer)
            .and_then(|(plot, crop)| {
                let soil = soil_at(fine, save, cell, usize::from(plot.layer));
                let growth = plot.growth(&farm.0, soil, now_s)?;
                Some(FarmAct::Crop {
                    cell,
                    ripe: matches!(growth.stage, Stage::Ripe | Stage::Withered),
                    plot,
                    crop,
                    growth,
                })
            })
    };
    let wild_on = |cell: u32, layer: usize| {
        wild_at(fine, save, farm, cell, layer, now_s).map(|crop| FarmAct::Wild { cell, crop })
    };
    let on_ground = aim.and_then(|target| {
        let (cell, layer) = (target.dig.cell, target.dig.layer);
        let material = digging::material_of(fine, save, (cell, layer))?;
        // A campfire is a light, walked through and passed by the eye ray,
        // so the ray meets the ground it stands on: F there opens it
        // (`step-videos` 5.2, found by the showcase's bot, which could not
        // open one any other way).
        let over = digging::material_of(fine, save, (cell, layer + 1))
            .filter(|m| m.is_lamp() && station::station_of(*m).is_some());
        let (layer, material) = match over {
            Some(lit) => (layer + 1, lit),
            None => (layer, material),
        };
        Some((cell, layer, material, target.distance))
    });
    // A plant nearer than the block the ray meets is what the eye is on.
    let plant = plant.filter(|p| on_ground.is_none_or(|(_, _, _, d)| p.distance <= d + 0.05));
    if let Some((cell, layer, material, d)) = on_ground
        && let Some(row) = station::station_of(material)
        && plant.is_none_or(|p| d <= p.distance)
    {
        return Some(FarmAct::Open { cell, layer, row });
    }
    if let Some(p) = plant
        && clutter.is_none_or(|c| p.distance <= c.distance)
        && let Some(act) = crop_on(p.cell, p.layer).or_else(|| wild_on(p.cell, p.layer))
    {
        return Some(act);
    }
    // A piece stands on the ground the ray goes on to meet: it is what the
    // eye is on when it lies no further than a hand's breadth past it.
    if let Some(c) = clutter
        && on_ground.is_none_or(|(_, _, _, d)| c.distance <= d + 0.3)
    {
        return Some(FarmAct::Gather {
            key: c.key,
            kind: c.kind,
        });
    }
    if let Some(p) = plant
        && let Some(act) = crop_on(p.cell, p.layer).or_else(|| wild_on(p.cell, p.layer))
    {
        return Some(act);
    }
    let (cell, layer, material, _) = on_ground?;
    if let Some(act) = crop_on(cell, layer).or_else(|| wild_on(cell, layer)) {
        return Some(act);
    }
    (shovel
        && farming::tillable(material)
        && digging::material_of(fine, save, (cell, layer + 1)) == Some(Material::Air)
        && !digging::under_standing_tree(fine, save, axe_logs, (cell, layer)))
    .then_some(FarmAct::Till {
        cell,
        layer,
        material,
    })
}

/// The eye and its look, from the active 3D camera.
/// Planet-local: render space less the planet's centre
/// (`movement-smoothness` design 6.1).
fn eye_ray(
    cameras: &Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    frame: Option<&pbd_app::planet::PlanetRenderFrame>,
) -> Option<(Vec3, Vec3)> {
    cameras.iter().find(|(_, c)| c.is_active).map(|(t, _)| {
        (
            pbd_app::render_origin::local_of(frame, t.translation()),
            t.forward().as_vec3(),
        )
    })
}

/// The logs a tree gives the axe before it falls, from the gathering's
/// settings (absent in a still capture).
pub(super) fn axe_logs(gather: Option<&pbd_app::config::GatherConfig>) -> u16 {
    gather.map_or_else(
        || pbd_core::gather::GatherSettings::default().axe_logs,
        |g| g.0.axe_logs,
    )
}

/// Offer the farm's act to the interact key.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn offer(
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    aim: Res<Aim>,
    tools: Res<pbd_app::fish::ToolSlot>,
    farm: Res<FarmConfig>,
    (fine, save, sun, time, scatter, gathering): (
        Res<PlanetFine>,
        Res<WorldSave>,
        Res<pbd_app::sky::Sun>,
        Res<Time>,
        Option<Res<pbd_app::config::ScatterSettings>>,
        Option<Res<pbd_app::config::GatherConfig>>,
    ),
    (mut interact, slots, power): (
        ResMut<Interact>,
        Option<Res<super::slots::Hotbar>>,
        Option<Res<pbd_app::power::PowerNow>>,
    ),
    mut last: Local<(
        pbd_app::interact::Recheck,
        Option<PlantHit>,
        Option<pbd_app::clutter::ClutterHit>,
        u64,
    )>,
) {
    if !walking.is_some_and(|w| w.active) {
        return;
    }
    let Some((eye, look)) = eye_ray(&cameras, frame.as_deref()) else {
        return;
    };
    let (recheck, plant, clutter, records) = &mut *last;
    // A take changes what stands without moving the eye or the fine set.
    let stored = save.records.len() as u64;
    if recheck.due(eye, look, fine.version, time.delta_secs()) || *records != stored {
        *records = stored;
        *plant = plant_on_ray(&fine, &save, &farm, eye, look, sun.clock.seconds);
        *clutter = scatter.as_deref().and_then(|s| {
            pbd_app::clutter::clutter_on_ray(
                &fine,
                &save,
                &pbd_app::clutter::odds(s),
                pbd_app::clutter::day_of(sun.clock.seconds),
                eye,
                look,
            )
        });
    }
    let shovel = tools.hands(slots.as_deref()).holds(Tool::Shovel);
    if let Some(act) = farm_act(
        &fine,
        &save,
        &farm,
        aim.target.as_ref(),
        *plant,
        *clutter,
        shovel,
        sun.clock.seconds,
        axe_logs(gathering.as_deref()),
    ) {
        let fertilizer = slots
            .as_deref()
            .is_some_and(|s| s.0.count(Item::Good(Good::FERTILIZER)) > 0);
        let soil_of = |cell: u32, plot: &Plot| soil_at(&fine, &save, cell, usize::from(plot.layer));
        interact.offer(match &act {
            // Any bucket in hand offers the watering, and says what it
            // holds: the waterings left, empty, or salt (design 11).
            FarmAct::Crop {
                cell, plot, crop, ..
            } if held_vessel(slots.as_deref()).is_some()
                && plot.can_water(&farm.0, soil_of(*cell, plot), sun.clock.seconds) =>
            {
                let bucket = held_vessel(slots.as_deref()).expect("checked");
                Offer::new(Act::Water, crop.row().name())
                    .with_detail(bucket_line(bucket, &save, &farm))
            }
            FarmAct::Crop {
                cell, plot, crop, ..
            } if fertilizer && plot.can_feed(&farm.0, soil_of(*cell, plot), sun.clock.seconds) => {
                Offer::new(Act::Fertilize, crop.row().name())
            }
            // A motor or bellows in hand fits to the station it fits
            // (`early-power`, "Fittings").
            FarmAct::Open { row, .. }
                if slots
                    .as_deref()
                    .is_some_and(|h| super::power::fits(&save, h, row.material)) =>
            {
                Offer::new(Act::Fit, row.name())
            }
            // A powered station says its power (`early-power` design 13.7).
            FarmAct::Open { cell, layer, row }
                if power.is_some()
                    && row
                        .material
                        .is_some_and(|m| pbd_core::power::node_kind(m).is_some()) =>
            {
                let node = pbd_core::power::Node::new(
                    *cell,
                    *layer as u16,
                    row.material
                        .and_then(pbd_core::power::node_kind)
                        .expect("checked"),
                );
                let line = pbd_app::power::look_line(
                    power.as_deref().expect("checked"),
                    &save,
                    &node,
                    false,
                );
                act.offer().with_detail(line)
            }
            _ => act.offer(),
        });
    } else if let Some(seed) = held_seed(slots.as_deref())
        && sow_on(&fine, &save, aim.target.as_ref()).is_some()
    {
        interact.offer(Offer::new(Act::Plant, seed.name()));
    } else if let Some(held) = slots.as_deref().filter(|s| holds_sapling(Some(s)))
        && sapling_takes(
            &fine,
            &save,
            &held.0,
            aim.target.as_ref(),
            axe_logs(gathering.as_deref()),
            sun.clock.seconds,
        )
    {
        interact.offer(Offer::new(Act::Plant, Good::SAPLING.name()));
    } else if let Some((good, plant)) = held_propagule(slots.as_deref())
        && let Some(t) = aim.target.as_ref()
    {
        let logs = axe_logs(gathering.as_deref());
        let block = (t.dig.cell, t.dig.layer);
        let tree = digging::generated_tree_stands(&fine, &save, logs, block.0);
        if propagule_takes(&fine, &save, plant, block, tree, logs).is_ok() {
            interact.offer(Offer::new(Act::Plant, good.name()));
        }
    }
}

/// The propagule in the selected slot and the plant it grows, if it is one
/// (`regrow-everything` design 1).
fn held_propagule(slots: Option<&super::slots::Hotbar>) -> Option<(Good, pbd_core::regrow::Plant)> {
    match slots?.0.held().map(|s| s.item) {
        Some(Item::Good(good)) => pbd_core::regrow::Plant::of_good(good).map(|p| (good, p)),
        _ => None,
    }
}

/// F on a growing crop with a water bucket in hand (`crop-watering` 1,
/// `crop-water` design 4): decided by the server's rule, which adds the
/// bucket's share of moisture and uses a tenth of the bucket; a joined game
/// asks the host with `Request::Water`. Whether it was watered.
#[allow(clippy::too_many_arguments)]
fn water(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    farm: &FarmConfig,
    cell: u32,
    crop: Crop,
    now_s: f64,
    note: &mut FarmNote,
    wall_s: f32,
) -> bool {
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::Water { cell });
        return true;
    }
    use pbd_core::net::protocol::Refusal;
    let after = match save.decide_water(cell, now_s, &farm.0, &slots.0) {
        Ok(after) => after,
        Err(Refusal::SaltWater) => {
            note.say(wall_s, tr("farm.salt_water"));
            return false;
        }
        Err(refusal) => {
            info!("WATER refused: {refusal:?}");
            return false;
        }
    };
    let empty =
        Vessel::in_item(after.held().map(|s| s.item)).filter(|(_, fill)| *fill == Fill::Empty);
    slots.0 = after;
    note.say(
        wall_s,
        if let Some((vessel, _)) = empty {
            empty_line(vessel)
        } else {
            tr_with("farm.watered", &[("crop", &crop.row().name())])
        },
    );
    info!("WATERED cell {cell} {}", crop.row().code);
    true
}

/// F on a growing crop with fertiliser in the pack (`sea-gathering` design
/// 6): one used, and the plot written fed, with the pack, in one line.
/// Whether it was fed.
#[allow(clippy::too_many_arguments)]
fn fertilize(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    farm: &FarmConfig,
    (cell, soil): (u32, farming::Soil),
    plot: &Plot,
    crop: Crop,
    now_s: f64,
    note: &mut FarmNote,
    wall_s: f32,
) -> bool {
    let Some(fed) = plot.fed_at(&farm.0, soil, now_s) else {
        return false;
    };
    let mut moved = slots.0.clone();
    if !moved.take_item(Item::Good(Good::FERTILIZER), 1) {
        return false;
    }
    if !save.store_with_hands(plot_record(cell, &fed), PLOT_SCHEMA, &moved) {
        error!("fertilize BLOCKED: the save did not accept it");
        return false;
    }
    slots.0 = moved;
    note.say(
        wall_s,
        tr_with("farm.fertilized", &[("crop", &crop.row().name())]),
    );
    info!("FERTILIZED cell {cell} {}", crop.row().code);
    true
}

/// The interact key on the farm: does what [`farm_act`] says.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn use_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut screen: ResMut<Screen>,
    walking: Option<Res<pbd_app::walking::WalkingReadout>>,
    aim: Res<Aim>,
    tools: Res<pbd_app::fish::ToolSlot>,
    farm: Res<FarmConfig>,
    mut station_at: ResMut<StationAt>,
    mut note: ResMut<FarmNote>,
    time: Res<Time>,
    (cameras, interact, scatter, gathering, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<Interact>>,
        Option<Res<pbd_app::config::ScatterSettings>>,
        Option<Res<pbd_app::config::GatherConfig>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    (mut gained, mut did, mut planted): (
        MessageWriter<Gained>,
        MessageWriter<pbd_app::missions::Did>,
        MessageWriter<Planted>,
    ),
    (mut fine, mut contact, mut save, mut slots, mut drops, sun): (
        ResMut<PlanetFine>,
        ResMut<PlanetContact>,
        ResMut<WorldSave>,
        ResMut<super::slots::Hotbar>,
        ResMut<Drops>,
        Res<pbd_app::sky::Sun>,
    ),
    (mut open_chest, walkers): (
        Option<ResMut<super::pack::OpenChest>>,
        Query<&avian3d::prelude::Position, With<pbd_app::walking::Walker>>,
    ),
) {
    if !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    // F shuts a station's panel as it opened it, and a chest's.
    if matches!(*screen, Screen::Forge | Screen::Kitchen)
        || (*screen == Screen::Pack && open_chest.as_deref().is_some_and(|open| open.0.is_some()))
    {
        *screen = Screen::Playing;
        return;
    }
    if *screen != Screen::Playing {
        return;
    }
    if !walking.is_some_and(|w| w.active && w.captured) {
        return;
    }
    if !pbd_app::interact::may(interact.as_deref(), Reader::Farm) {
        return;
    }
    let wall_s = time.elapsed_secs();
    let now_s = sun.clock.seconds;
    let plant = eye_ray(&cameras, frame.as_deref())
        .and_then(|(eye, look)| plant_on_ray(&fine, &save, &farm, eye, look, now_s));
    let day = pbd_app::clutter::day_of(now_s);
    let clutter = eye_ray(&cameras, frame.as_deref())
        .zip(scatter.as_deref())
        .and_then(|((eye, look), s)| {
            pbd_app::clutter::clutter_on_ray(
                &fine,
                &save,
                &pbd_app::clutter::odds(s),
                day,
                eye,
                look,
            )
        });
    let shovel = tools.hands(Some(&*slots)).holds(Tool::Shovel);
    let act = farm_act(
        &fine,
        &save,
        &farm,
        aim.target.as_ref(),
        plant,
        clutter,
        shovel,
        now_s,
        axe_logs(gathering.as_deref()),
    );
    let Some(act) = act else {
        // A seed in hand: F sows it, or says why not (`crop-watering` 5).
        if let Some(seed) = held_seed(Some(&slots))
            && let Some(target) = aim.target
        {
            self::plant(
                &mut Edited {
                    fine: &mut fine,
                    contact: &mut contact,
                    save: &mut save,
                    slots: &mut slots,
                    drops: &mut drops,
                    now_s,
                },
                target.dig.cell,
                target.dig.layer,
                seed,
                &mut note,
                wall_s,
                &mut planted,
            );
            return;
        }
        // A propagule in hand: F plants it, or says why not
        // (`regrow-everything` design 7).
        if held_propagule(Some(&slots)).is_some()
            && let Some(target) = aim.target
        {
            digging::plant_propagule(
                &fine,
                &mut save,
                &mut slots,
                (target.dig.cell, target.dig.layer),
                axe_logs(gathering.as_deref()),
                now_s,
                &mut note,
                wall_s,
            );
            return;
        }
        // A sapling in hand: F plants it where a tree was cut down, or says
        // where it goes (`tree-saplings` design 3).
        if holds_sapling(Some(&slots))
            && let Some(target) = aim.target
        {
            digging::plant_sapling(
                &mut save,
                &mut slots,
                (target.dig.cell, target.dig.layer),
                axe_logs(gathering.as_deref()),
                now_s,
                &mut note,
                wall_s,
            );
            return;
        }
        // Tillable ground under a block or a tree: say why F does nothing.
        if shovel
            && let Some(target) = aim.target
            && digging::material_of(&fine, &save, (target.dig.cell, target.dig.layer))
                .is_some_and(farming::tillable)
        {
            let block = (target.dig.cell, target.dig.layer);
            if digging::under_standing_tree(&fine, &save, axe_logs(gathering.as_deref()), block) {
                note.say(wall_s, tr("farm.tree_first"));
            } else {
                note.say(wall_s, tr("farm.till_under_block"));
            }
        }
        return;
    };
    let (cell, layer, material) = match act {
        // A chest opens beside the pack (`storage-chests` design 3), within
        // the hold's reach of the walker.
        FarmAct::Open { cell, layer, row } if row.material == Some(Material::Chest) => {
            let centre = frame.as_deref().copied().unwrap_or_default();
            let near = walkers
                .iter()
                .next()
                .map(|p| p.0.as_dvec3() - centre.physics_center())
                .and_then(|walker| super::pack::chest_distance(&fine, walker, cell, layer as u16))
                .is_some_and(|d| d <= super::pack::HOLD_REACH_M);
            if let (true, Some(open)) = (near, open_chest.as_deref_mut()) {
                open.0 = Some((cell, layer as u16));
                *screen = Screen::Pack;
                info!("CHEST_OPEN cell {cell} layer {layer}");
            } else {
                note.say(wall_s, tr("farm.too_far"));
            }
            return;
        }
        FarmAct::Open { cell, layer, row } if super::power::fits(&save, &slots, row.material) => {
            if let Some(m) = row.material {
                super::power::fit_station(
                    &mut save,
                    &mut slots,
                    (cell, layer as u16),
                    m,
                    &mut note,
                    wall_s,
                );
            }
            return;
        }
        FarmAct::Open { cell, layer, row } => {
            station_at.0 = Some((cell, layer as u16));
            // The kitchen's stations have their own panel (`cooking` design S4).
            *screen = super::kitchen::screen_for(row);
            info!("opened the {} at cell {cell} layer {layer}", row.name());
            return;
        }
        FarmAct::Crop {
            cell,
            plot,
            crop,
            ripe: false,
            ..
        } if holds_water(Some(&slots))
            && plot.can_water(
                &farm.0,
                soil_at(&fine, &save, cell, usize::from(plot.layer)),
                now_s,
            ) =>
        {
            let can = held_vessel(Some(&slots)).is_some_and(|(v, _)| v == Vessel::Can);
            if water(
                &mut save, &mut slots, &farm, cell, crop, now_s, &mut note, wall_s,
            ) {
                // The starter missions' pour water step (design 4), and the
                // can's own (`crop-water` design 12).
                did.write(pbd_app::missions::Did::new(
                    pbd_core::missions::Kind::Pour,
                    if can { "can" } else { "water" },
                    1,
                ));
            }
            return;
        }
        FarmAct::Crop {
            ripe: false, crop, ..
        } if slots.0.held().map(|s| s.item) == Some(Item::Good(Good::SEA_BUCKET)) => {
            let _ = crop;
            note.say(wall_s, tr("farm.salt_water"));
            return;
        }
        // An empty bucket or can says so, and waters nothing (design 11
        // and 12).
        FarmAct::Crop {
            cell,
            plot,
            ripe: false,
            ..
        } if held_vessel(Some(&slots)).is_some_and(|(_, fill)| fill == Fill::Empty)
            && plot.can_water(
                &farm.0,
                soil_at(&fine, &save, cell, usize::from(plot.layer)),
                now_s,
            ) =>
        {
            let (vessel, _) = held_vessel(Some(&slots)).expect("checked");
            note.say(wall_s, empty_line(vessel));
            return;
        }
        FarmAct::Crop {
            cell,
            plot,
            crop,
            ripe: false,
            ..
        } if slots.0.count(Item::Good(Good::FERTILIZER)) > 0
            && plot.can_feed(
                &farm.0,
                soil_at(&fine, &save, cell, usize::from(plot.layer)),
                now_s,
            ) =>
        {
            let soil = soil_at(&fine, &save, cell, usize::from(plot.layer));
            fertilize(
                &mut save,
                &mut slots,
                &farm,
                (cell, soil),
                &plot,
                crop,
                now_s,
                &mut note,
                wall_s,
            );
            return;
        }
        FarmAct::Crop {
            cell, plot, crop, ..
        } => {
            let soil = soil_at(&fine, &save, cell, usize::from(plot.layer));
            harvest(
                &mut save,
                &mut slots,
                &farm,
                (cell, soil),
                plot,
                crop,
                now_s,
                &mut note,
                wall_s,
                &mut gained,
            );
            return;
        }
        FarmAct::Wild { cell, crop } => {
            pick(
                &mut save,
                &mut slots,
                &farm,
                cell,
                crop,
                now_s,
                &mut note,
                wall_s,
                &mut gained,
            );
            return;
        }
        FarmAct::Gather { key, kind } => {
            gather(
                &mut save,
                &mut slots,
                key,
                kind,
                day,
                &mut note,
                wall_s,
                &mut gained,
            );
            return;
        }
        FarmAct::Till {
            cell,
            layer,
            material,
        } => (cell, layer, material),
    };
    let seed = farming::sprouts_seed(material)
        .then(|| farming::seed_turned_up(cell, place_or_none(&fine, cell, layer)))
        .flatten();
    let tilled = apply_edit(
        &mut Edited {
            fine: &mut fine,
            contact: &mut contact,
            save: &mut save,
            slots: &mut slots,
            drops: &mut drops,
            now_s,
        },
        Hands::Till(seed.map(Item::Good)),
        cell,
        layer,
        Material::Tilled,
    );
    if tilled.is_some() {
        // What the starter missions count: a cell tilled.
        did.write(pbd_app::missions::Did::block(
            pbd_core::missions::Kind::Till,
            material,
        ));
        if let Some(seed) = seed {
            gained.write(Gained {
                item: Item::Good(seed),
                count: 1,
                how: How::Found,
            });
        }
        // A seed turned up is the toast's to say (`item-toasts` decision 6).
        note.say(wall_s, tr("farm.tilled"));
    }
}

/// Harvest a crop, or say how long it has left.
#[allow(clippy::too_many_arguments)]
fn harvest(
    save: &mut WorldSave,
    slots: &mut super::slots::Hotbar,
    farm: &FarmConfig,
    (cell, soil): (u32, farming::Soil),
    plot: Plot,
    crop: Crop,
    now_s: f64,
    note: &mut FarmNote,
    wall_s: f32,
    gained: &mut MessageWriter<Gained>,
) {
    let row = crop.row();
    // A joined game asks the host (`multiplayer` design 26).
    if save.joined() {
        save.send_request(pbd_core::net::protocol::Request::Harvest { cell });
        return;
    }
    let tuning = farm.0.of(crop);
    let withered = plot.stage(&farm.0, soil, now_s) == Some(Stage::Withered);
    let (produce, seeds) = if withered {
        (0, farm.0.water.withered_seeds)
    } else {
        (plot.produce(&farm.0, crop), tuning.seeds)
    };
    use pbd_core::net::protocol::Refusal;
    let moved = match save.decide_harvest(cell, now_s, &farm.0, &slots.0) {
        Ok(moved) => moved,
        Err(Refusal::NotRipe) => {
            let growth = plot.growth(&farm.0, soil, now_s);
            let said = match (
                growth.and_then(|g| g.hours_left),
                plot.ripe_in_s(&farm.0, soil, now_s),
            ) {
                (Some(hours), _) => dry_line(hours).to_string(),
                (None, Some(left_s)) => {
                    let left_h = left_s / farming::water::HOUR_S;
                    tr_with(
                        "farm.ripe_in",
                        &[
                            ("crop", &row.name()),
                            ("hours", &format!("{:.0}", left_h.ceil())),
                        ],
                    )
                    .to_string()
                }
                // no answer from the water as it is (it would dry first):
                // the time it takes kept watered (`crop-water` design 10)
                (None, None) => match growth {
                    Some(g) => {
                        let left_h = f64::from(1.0 - g.progress.clamp(0.0, 1.0))
                            * farm.0.span_s(crop)
                            / farming::water::HOUR_S;
                        tr_with(
                            "farm.ripe_in",
                            &[
                                ("crop", &row.name()),
                                ("hours", &format!("{:.0}", left_h.ceil().max(1.0))),
                            ],
                        )
                        .to_string()
                    }
                    None => tr_with("farm.growing", &[("crop", &row.name())]).to_string(),
                },
            };
            note.say(wall_s, said);
            return;
        }
        Err(Refusal::NoRoom) => {
            note.say(wall_s, tr("farm.no_room_harvest"));
            return;
        }
        Err(refusal) => {
            error!("harvest BLOCKED: {refusal:?}");
            return;
        }
    };
    slots.0 = moved;
    if produce > 0 {
        gained.write(Gained {
            item: Item::Good(row.produce),
            count: produce,
            how: How::Harvested,
        });
    }
    gained.write(Gained {
        item: Item::Good(row.seed),
        count: seeds,
        how: How::Harvested,
    });
    note.say(
        wall_s,
        if withered {
            tr_with("farm.cleared", &[("seeds", &seeds)])
        } else {
            tr_with(
                "farm.harvested",
                &[
                    ("produce", &produce),
                    ("crop", &row.name()),
                    ("seeds", &seeds),
                ],
            )
        },
    );
}

/// The `crop-water` world process (design 6): once a game hour of world
/// time, rain on the plots in the loaded area that lie open to the sky, and
/// any wither found, written as the world's. Drying and growth are derived
/// and never written; a field nobody is near gets no rain. The first time a
/// world opens under the rule it writes its `crop_water` record (design 7).
/// A joined game leaves all of it to the host.
#[allow(clippy::too_many_arguments)]
pub fn step_water(
    mut save: ResMut<WorldSave>,
    farm: Res<FarmConfig>,
    sun: Res<pbd_app::sky::Sun>,
    fine: Option<Res<PlanetFine>>,
    contact: Option<Res<PlanetContact>>,
    air: Option<Res<pbd_app::atmosphere::Air>>,
    mut last: Local<Option<f64>>,
) {
    if save.joined() {
        return;
    }
    let now_s = sun.clock.seconds;
    if save.open_crop_water(now_s).is_none() {
        return;
    }
    let step_s = f64::from(farm.0.water.step_hours) * farming::water::HOUR_S;
    let Some(before) = *last else {
        *last = Some(now_s);
        return;
    };
    if now_s - before < step_s {
        // A clock set back starts the step again.
        if now_s < before {
            *last = Some(now_s);
        }
        return;
    }
    *last = Some(now_s);
    // Rain is the sky's now, so a long jump of the clock gets one step's.
    let hours = ((now_s - before) / farming::water::HOUR_S).min(f64::from(farm.0.water.step_hours));
    let Some(fine) = fine else { return };
    let place = |cell: u32, layer: u16| {
        let record = digging::record_of(&fine, cell)?;
        let d = direction_of(&fine, record)?;
        let soil = soil_at(&fine, &save, cell, usize::from(layer));
        let rain = match (air.as_deref(), contact.as_deref()) {
            (Some(air), Some(contact)) => {
                let top = d * (contact.sample(d).radius + 2.5);
                if contact.open_to_sky(top) {
                    pbd_core::weather::rain_at(&air.now, d)
                } else {
                    0.0
                }
            }
            _ => 0.0,
        };
        Some((soil, rain))
    };
    // The places first, so the save is free to write.
    let places: Vec<(u32, (farming::Soil, f32))> = save
        .records
        .of_kind(PLOT_KIND)
        .filter_map(|r| {
            let plot = r.read::<Plot>()?;
            let cell = r.id as u32;
            Some((cell, place(cell, plot.layer)?))
        })
        .collect();
    let wrote = save.step_crop_water(&farm.0, now_s, hours as f32, |cell, _| {
        places
            .binary_search_by_key(&cell, |p| p.0)
            .ok()
            .map(|i| places[i].1)
    });
    if wrote > 0 {
        info!("CROP_WATER {wrote} plots");
    }
}

/// The note under the crosshair.
pub fn spawn_note(mut commands: Commands) {
    commands.spawn((
        pbd_app::ui_kit::KitText::new(Localized::empty(), pbd_app::ui_kit::LABEL)
            .outline(pbd_app::ui_kit::INK),
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(60),
            margin: UiRect::left(px(-120)),
            width: px(240),
            justify_content: JustifyContent::Center,
            ..default()
        },
        NoteText,
    ));
}

pub fn show_note(
    mut note: ResMut<FarmNote>,
    time: Res<Time>,
    mut text: Query<&mut pbd_app::ui_kit::KitText, With<NoteText>>,
    road: Option<ResMut<pbd_app::roads::RoadSay>>,
) {
    // A road's refusal (`townsfolk` design 39 and 40) shows as the note.
    if let Some(mut road) = road
        && let Some(line) = road.0.take()
    {
        note.say(time.elapsed_secs(), line);
    }
    if !note.text.is_empty() && time.elapsed_secs() > note.until_s {
        note.text.clear();
    }
    for mut words in &mut text {
        if words.text != note.text {
            words.text = Localized::verbatim(note.text.clone());
        }
    }
}

// ---------------------------------------------------------------- drawing

/// How far from the eye crops and forges are drawn, m.
pub(super) const SHOWN_M: f32 = 64.0;
/// How long a crop takes to fade in or out, s.
pub(super) const FADE_S: f32 = 0.6;

/// The crops' and forges' meshes and materials, made once.
#[derive(Resource)]
pub struct FarmLooks {
    /// Three clumps of crossed quads, base at the origin, Y up.
    clumps: Handle<Mesh>,
    /// A wild plant: one bush of crossed quads.
    wild: Handle<Mesh>,
    /// By crop, then stage (the withered card last).
    stages: Vec<[Handle<StandardMaterial>; 5]>,
    chimney: Handle<Mesh>,
    iron: Handle<StandardMaterial>,
    flame: Handle<Mesh>,
    fire: Handle<StandardMaterial>,
    /// The chest and the workbench as models (`station-models` design 2):
    /// a mesh per texture, each with its material.
    chest_model: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    workbench_model: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// The carpenter's bench's board, saw and square (`furniture` design
    /// 1), in the oak and the iron.
    carpenter_wood: Handle<Mesh>,
    carpenter_iron: Handle<Mesh>,
    plank_tex: Handle<StandardMaterial>,
    iron_tex: Handle<StandardMaterial>,
    /// The drafting table's board and its sheet (`building-planner` design
    /// 3), in the plank and the linen.
    drafting_wood: Handle<Mesh>,
    drafting_sheet: Handle<Mesh>,
    linen_tex: Handle<StandardMaterial>,
}

/// A model as one mesh per texture, each with the town's texture at its
/// manifest's scale (`station-models` design 2), sampled nearest.
fn model_parts(
    polys: &[pbd_core::furniture::model::Poly],
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
    let mut names: Vec<&'static str> = polys.iter().map(|p| p.texture).collect();
    names.sort_unstable();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let repeat_m = match name {
                pbd_core::furniture::model::TOP | pbd_core::furniture::model::BOARDS => 2.0,
                _ => 1.0,
            };
            let material = materials.add(StandardMaterial {
                base_color_texture: Some(pbd_app::towns::texture(assets, name)),
                perceptual_roughness: if name == pbd_core::furniture::model::IRON {
                    0.6
                } else {
                    0.92
                },
                ..default()
            });
            (meshes.add(polys_mesh(polys, &[name], repeat_m)), material)
        })
        .collect()
}

/// A mesh of the faces of `polys` in textures `keep`, shaded smooth where
/// the model says; a face with its own texture coordinates (a chest's
/// painted bands) keeps them, the rest take the town's world mapping.
fn polys_mesh(polys: &[pbd_core::furniture::model::Poly], keep: &[&str], repeat_m: f32) -> Mesh {
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for poly in polys.iter().filter(|p| keep.contains(&p.texture)) {
        let n = poly.normal();
        // The town's world mapping at the texture's own scale, so its texels
        // match the walls'; each point its own normal, shaded smooth.
        let uv = |p: Vec3| -> [f32; 2] {
            let s = 1.0 / repeat_m;
            if n.y.abs() > 0.7 {
                return [p.x * s, -p.z * s];
            }
            let l = n.x.hypot(n.z).max(1e-6);
            [(p.x * -n.z + p.z * n.x) / l * s, -p.y * s]
        };
        for i in 1..poly.points.len().saturating_sub(1) {
            for k in [0, i, i + 1] {
                let p = poly.points[k];
                positions.push(p.to_array());
                normals.push(poly.normals[k].to_array());
                uvs.push(match &poly.uvs {
                    Some(own) => own[k].to_array(),
                    None => uv(p),
                });
            }
        }
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// The path of a crop's stage sprite (decision 5).
pub fn stage_sprite(crop: Crop, stage: Stage) -> String {
    format!(
        "items/crops/{}_{}.png",
        crop.row().code.replace('-', "_"),
        stage.index()
    )
}

/// Three clumps, each a pair of crossed quads `size` metres square, on a
/// ring of `ring` metres. Normals point up, as the ground clutter's do, so a
/// clump is lit like the ground under it rather than like a wall.
pub(super) fn clumps_mesh(size: f32, ring: f32) -> Mesh {
    let (mut positions, mut normals, mut uvs, mut indices) = (
        Vec::<[f32; 3]>::new(),
        Vec::new(),
        Vec::new(),
        Vec::<u32>::new(),
    );
    for k in 0..3 {
        let a = std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 3.0;
        let centre = Vec3::new(a.cos() * ring, 0.0, a.sin() * ring);
        for q in 0..2 {
            let turn = a + q as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
            let across = Vec3::new(turn.cos(), 0.0, turn.sin()) * (size * 0.5);
            let base = positions.len() as u32;
            for (corner, uv) in [
                (centre - across, [0.0, 1.0]),
                (centre + across, [1.0, 1.0]),
                (centre + across + Vec3::Y * size, [1.0, 0.0]),
                (centre - across + Vec3::Y * size, [0.0, 0.0]),
            ] {
                positions.push(corner.to_array());
                normals.push([0.0, 1.0, 0.0]);
                uvs.push(uv);
            }
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(bevy::mesh::Indices::U32(indices))
}

/// A sprite cut out by an alpha test, both sides, never blended (M8).
/// Not `double_sided`: that flips the back face's normal down and draws one
/// side dark. Both sides keep the card's up normal, one shade lit as the
/// ground is (owner, 2026-11-28: "stick to one shade of color").
pub(super) fn cutout(texture: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(texture),
        alpha_mode: AlphaMode::Mask(0.5),
        cull_mode: None,
        double_sided: false,
        perceptual_roughness: 0.95,
        reflectance: 0.1,
        ..default()
    }
}

pub fn make_looks(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let stages = Crop::all()
        .map(|crop| {
            Stage::ALL.map(|stage| materials.add(cutout(assets.load(stage_sprite(crop, stage)))))
        })
        .collect();
    let looks = FarmLooks {
        clumps: meshes.add(clumps_mesh(1.1, 0.62)),
        wild: meshes.add(clumps_mesh(0.95, 0.12)),
        stages,
        chimney: meshes.add(Cuboid::new(0.34, 0.9, 0.34)),
        iron: materials.add(StandardMaterial {
            base_color: Color::srgb(0.16, 0.15, 0.14),
            perceptual_roughness: 0.8,
            ..default()
        }),
        flame: meshes.add(clumps_mesh(0.45, 0.0)),
        chest_model: model_parts(
            &pbd_core::furniture::model::station_chest(),
            &mut meshes,
            &mut materials,
            &assets,
        ),
        workbench_model: model_parts(
            &pbd_core::furniture::model::workbench(),
            &mut meshes,
            &mut materials,
            &assets,
        ),
        carpenter_wood: meshes.add(polys_mesh(
            &pbd_core::furniture::model::carpenter_top(),
            &[
                pbd_core::furniture::model::FRAME,
                pbd_core::furniture::model::TOP,
            ],
            2.0,
        )),
        carpenter_iron: meshes.add(polys_mesh(
            &pbd_core::furniture::model::carpenter_top(),
            &[pbd_core::furniture::model::IRON],
            1.0,
        )),
        // The carpenter's bench's board and tools in the town's own plank
        // and iron, sampled nearest (owner: "Make sure things have textures").
        plank_tex: materials.add(StandardMaterial {
            base_color_texture: Some(pbd_app::towns::texture(&assets, "plank")),
            perceptual_roughness: 0.92,
            ..default()
        }),
        drafting_wood: meshes.add(polys_mesh(
            &pbd_core::furniture::model::drafting_top(),
            &[
                pbd_core::furniture::model::FRAME,
                pbd_core::furniture::model::TOP,
            ],
            2.0,
        )),
        drafting_sheet: meshes.add(polys_mesh(
            &pbd_core::furniture::model::drafting_top(),
            &[pbd_core::furniture::model::SHEET],
            1.0,
        )),
        linen_tex: materials.add(StandardMaterial {
            base_color_texture: Some(pbd_app::towns::texture(&assets, "linen")),
            perceptual_roughness: 0.95,
            ..default()
        }),
        iron_tex: materials.add(StandardMaterial {
            base_color_texture: Some(pbd_app::towns::texture(&assets, "iron")),
            perceptual_roughness: 0.6,
            ..default()
        }),
        // The flame draws its own light, unlit, as a lamp's flame does.
        fire: materials.add(StandardMaterial {
            base_color_texture: Some(assets.load("items/crops/flame.png")),
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            double_sided: true,
            unlit: true,
            ..default()
        }),
    };
    // One of each kind of mesh stands hidden under the ground from the first
    // frame, so the loading screen compiles their pipelines (CLAUDE.md, "a
    // loading screen on boot") rather than the first crop planted.
    commands
        .spawn((
            LitByField,
            LitLikeTerrain,
            Transform::default(),
            Visibility::Hidden,
            Prewarm,
        ))
        .with_children(|root| {
            root.spawn((
                Mesh3d(looks.clumps.clone()),
                MeshMaterial3d(looks.stages[0][0].clone()),
            ));
            root.spawn((
                Mesh3d(looks.chimney.clone()),
                MeshMaterial3d(looks.iron.clone()),
            ));
            root.spawn((
                Mesh3d(looks.flame.clone()),
                MeshMaterial3d(looks.fire.clone()),
            ));
        });
    commands.insert_resource(looks);
}

/// The hidden set the loading screen warms from.
#[derive(Component)]
pub struct Prewarm;

/// One crop drawn on one cell.
#[derive(Component)]
pub struct CropView {
    cell: u32,
    /// A wild plant rather than a sown crop.
    wild: bool,
    crop: Crop,
    stage: Stage,
    layer: u16,
    leaving: bool,
}

/// One forge's chimney (and flame).
#[derive(Component)]
pub struct ForgeView {
    cell: u32,
    layer: u16,
    working: bool,
    leaving: bool,
}

impl ForgeView {
    /// The station's cell and layer.
    pub fn at(&self) -> (u32, u16) {
        (self.cell, self.layer)
    }
}

#[derive(Component)]
pub struct Flame;

/// Where a cell's top is, and the turn that stands a thing up on it.
pub(super) fn standing(
    fine: &PlanetFine,
    record: usize,
    layer: usize,
    turn: f32,
) -> Option<Transform> {
    let up = direction_of(fine, record)?;
    let at = up * (planet_radius() + column::layer_altitude(layer) + 1.0);
    let rotation = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(turn);
    Some(Transform::from_translation(at).with_rotation(rotation))
}

/// Which record each cell key is, rebuilt when the fine set moves.
#[derive(Default)]
pub struct Keys {
    version: u64,
    map: HashMap<u32, usize>,
}

impl Keys {
    fn refresh(&mut self, fine: &PlanetFine) {
        if self.version != fine.version || self.map.is_empty() {
            self.map = fine
                .set
                .finest_records()
                .iter()
                .enumerate()
                .map(|(i, r)| (r.key(), i))
                .collect();
            self.version = fine.version;
        }
    }
}

/// Keep the drawn crops and forges in step with the records and the clock,
/// and fade each in, out and between stages (decision 5).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn show(
    mut commands: Commands,
    looks: Option<Res<FarmLooks>>,
    fine: Res<PlanetFine>,
    save: Res<WorldSave>,
    farm: Res<FarmConfig>,
    recipes: Res<Recipes>,
    sun: Res<pbd_app::sky::Sun>,
    time: Res<Time>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    mut crops: Query<(Entity, &mut CropView, &mut Faded), Without<ForgeView>>,
    mut forges: Query<(Entity, &mut ForgeView, &mut Faded, &Children), Without<CropView>>,
    mut flames: Query<&mut Visibility, With<Flame>>,
    mut keys: Local<Keys>,
    mut since: Local<f32>,
    paving: Option<Res<pbd_app::roads::paving::PavingLooks>>,
) {
    let Some(looks) = looks else { return };
    let Some(paving) = paving else { return };
    let dt = time.delta_secs();
    let step = dt / FADE_S;
    // Fades run every frame.
    for (entity, view, mut faded) in &mut crops {
        let goal = if view.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if view.leaving && faded.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, view, mut faded, _) in &mut forges {
        let goal = if view.leaving { 1.0 } else { 0.0 };
        faded.0 = (faded.0 + (goal - faded.0).clamp(-step, step)).clamp(0.0, 1.0);
        if view.leaving && faded.0 >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
    *since += dt;
    if *since < 0.25 {
        return;
    }
    *since = 0.0;
    let Some(eye) = cameras
        .iter()
        .find(|(_, c)| c.is_active)
        .map(|(t, _)| pbd_app::render_origin::local_of(frame.as_deref(), t.translation()))
    else {
        return;
    };
    // Spawned in render space from the planet-local stand.
    let drawn = |mut t: Transform| {
        t.translation = pbd_app::render_origin::drawn_of(frame.as_deref(), t.translation);
        t
    };
    keys.refresh(&fine);
    let now_s = sun.clock.seconds;
    let near = |record: usize, layer: usize| -> Option<Transform> {
        let t = standing(&fine, record, layer, 0.0)?;
        (t.translation.distance(eye) < SHOWN_M).then_some(t)
    };
    // The crops that should stand.
    let mut wanted: HashMap<u32, (Crop, Stage, u16, usize, bool)> = HashMap::new();
    for record in save.records.of_kind(PLOT_KIND) {
        let Some(plot) = record.read::<Plot>() else {
            continue;
        };
        let Some(crop) = plot.crop() else { continue };
        let cell = record.id as u32;
        let Some(&index) = keys.map.get(&cell) else {
            continue;
        };
        let Some(column) = fine.set.columns.column(index) else {
            continue;
        };
        let layer = usize::from(plot.layer);
        if column.material(layer) != Material::Tilled || column.material(layer + 1) != Material::Air
        {
            continue;
        }
        if near(index, layer).is_none() {
            continue;
        }
        let stage = stage_of(&fine, &save, &farm, cell, &plot, now_s);
        wanted.insert(cell, (crop, stage, plot.layer, index, false));
    }
    // The wild plants (decision 14): derived, on the grassy tops near the
    // eye that have not been picked.
    let reach = (SHOWN_M / planet_radius()).cos();
    let toward = eye.normalize_or(Vec3::Y);
    for (index, record) in fine.set.finest_records().iter().enumerate() {
        let up = Vec3::from_slice(&record.direction_height[..3]);
        if up.dot(toward) < reach * up.length() {
            continue;
        }
        let Some(column) = fine.set.columns.column(index) else {
            continue;
        };
        let Some(top) = column.surface() else {
            continue;
        };
        if !farming::sprouts_seed(column.material(top)) || column.material(top + 1) != Material::Air
        {
            continue;
        }
        let cell = record.key();
        if wanted.contains_key(&cell) || wild_picked(&save, cell, now_s) || grows_tree(record) {
            continue;
        }
        let height = column::layer_altitude(top) + 1.0;
        let biome = pbd_core::planet_gen::biome_at(
            pbd_app::planet::terrain_config(),
            up.normalize_or(Vec3::Y),
            height,
        );
        if let Some(crop) = farm
            .0
            .wild_crop(save.identity.seed, cell, Climate::of(biome))
            && near(index, top).is_some()
        {
            wanted.insert(cell, (crop, Stage::Ripe, top as u16, index, true));
        }
    }
    for (_, mut view, _) in &mut crops {
        if view.leaving {
            continue;
        }
        match wanted.get(&view.cell) {
            Some(&(crop, stage, layer, _, wild))
                if (crop, stage, layer, wild) == (view.crop, view.stage, view.layer, view.wild) =>
            {
                wanted.remove(&view.cell);
            }
            _ => view.leaving = true,
        }
    }
    for (cell, (crop, stage, layer, index, wild)) in wanted {
        let turn = (cell % 360) as f32 * std::f32::consts::PI / 180.0;
        let Some(transform) = standing(&fine, index, usize::from(layer), turn).map(drawn) else {
            continue;
        };
        commands
            .spawn((
                transform,
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                CropView {
                    cell,
                    wild,
                    crop,
                    stage,
                    layer,
                    leaving: false,
                },
            ))
            .with_child((
                Mesh3d(if wild {
                    looks.wild.clone()
                } else {
                    looks.clumps.clone()
                }),
                MeshMaterial3d(looks.stages[crop.index()][stage.index()].clone()),
            ));
    }
    // The forges, workbenches and chests: every such block an edit placed,
    // near the eye. A campfire is a light, drawn by the column pass
    // (`cooking` S2).
    let mut wanted: HashMap<(u32, u16), (usize, bool, Material)> = HashMap::new();
    for edit in save.edits.all() {
        if !matches!(
            edit.material,
            Material::Forge
                | Material::Workbench
                | Material::Carpenter
                | Material::DraftingTable
                | Material::Grinder
                | Material::Mixer
                | Material::TanningRack
                | Material::Still
                | Material::Chest
        ) {
            continue;
        }
        let Some(&index) = keys.map.get(&edit.cell) else {
            continue;
        };
        let Some(column) = fine.set.columns.column(index) else {
            continue;
        };
        let layer = usize::from(edit.layer);
        if column.material(layer) != edit.material || near(index, layer).is_none() {
            continue;
        }
        // The drafting table queues no jobs (`building-planner` design 3).
        let working = station::station_of(edit.material).is_some_and(|row| {
            station_state(&save, edit.cell, edit.layer, row).working(&recipes.0, now_s)
        });
        wanted.insert((edit.cell, edit.layer), (index, working, edit.material));
    }
    for (_, mut view, _, children) in &mut forges {
        if view.leaving {
            continue;
        }
        match wanted.remove(&(view.cell, view.layer)) {
            Some((_, working, _)) => {
                view.working = working;
                for child in children.iter() {
                    if let Ok(mut shown) = flames.get_mut(child) {
                        let want = if working {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                        if *shown != want {
                            *shown = want;
                        }
                    }
                }
            }
            None => view.leaving = true,
        }
    }
    for ((cell, layer), (index, working, material)) in wanted {
        let Some(transform) = standing(&fine, index, usize::from(layer), 0.0).map(drawn) else {
            continue;
        };
        if material.modelled() {
            // A chest or a workbench is a model standing on its cell's floor
            // (`station-models` design 3); the terrain does not draw the cell.
            let parts = if material == Material::Chest {
                &looks.chest_model
            } else {
                &looks.workbench_model
            };
            let mut transform = transform;
            transform.translation -= transform.rotation * Vec3::Y;
            commands
                .spawn((
                    transform,
                    Visibility::default(),
                    LitByField,
                    LitLikeTerrain,
                    Faded(1.0),
                    ForgeView {
                        cell,
                        layer,
                        working: false,
                        leaving: false,
                    },
                ))
                .with_children(|piece| {
                    for (mesh, material) in parts {
                        piece.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                    }
                });
            continue;
        }
        if material == Material::DraftingTable {
            // Its board tipped to the front with a sheet on it
            // (`building-planner` design 3), in the plank and the linen.
            commands
                .spawn((
                    transform,
                    Visibility::default(),
                    LitByField,
                    LitLikeTerrain,
                    Faded(1.0),
                    ForgeView {
                        cell,
                        layer,
                        working: false,
                        leaving: false,
                    },
                ))
                .with_children(|table| {
                    table.spawn((
                        Mesh3d(looks.drafting_wood.clone()),
                        MeshMaterial3d(looks.plank_tex.clone()),
                    ));
                    table.spawn((
                        Mesh3d(looks.drafting_sheet.clone()),
                        MeshMaterial3d(looks.linen_tex.clone()),
                    ));
                });
            continue;
        }
        if material == Material::Carpenter {
            // A board laid on it, a saw across the board and a square at
            // its end (`furniture` design 1).
            commands
                .spawn((
                    transform,
                    Visibility::default(),
                    LitByField,
                    LitLikeTerrain,
                    Faded(1.0),
                    ForgeView {
                        cell,
                        layer,
                        working: false,
                        leaving: false,
                    },
                ))
                .with_children(|bench| {
                    bench.spawn((
                        Mesh3d(looks.carpenter_wood.clone()),
                        MeshMaterial3d(looks.plank_tex.clone()),
                    ));
                    bench.spawn((
                        Mesh3d(looks.carpenter_iron.clone()),
                        MeshMaterial3d(looks.iron_tex.clone()),
                    ));
                });
            continue;
        }
        if matches!(
            material,
            Material::Grinder | Material::Mixer | Material::TanningRack | Material::Still
        ) {
            // The gravel stations (`townsfolk` design 41) and Survival's
            // (`survival-mode` design 17, 18): shaped forms of timber,
            // iron, stone and hide, lit as the ground is.
            let parts = match material {
                Material::Grinder => &paving.grinder,
                Material::Mixer => &paving.mixer,
                Material::TanningRack => &paving.tanning_rack,
                _ => &paving.still,
            };
            commands
                .spawn((
                    transform,
                    Visibility::default(),
                    LitByField,
                    LitLikeTerrain,
                    Faded(1.0),
                    ForgeView {
                        cell,
                        layer,
                        working: false,
                        leaving: false,
                    },
                ))
                .with_children(|station| {
                    for (stuff, mesh) in parts {
                        station.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(paving.material(*stuff)),
                        ));
                    }
                });
            continue;
        }
        // The chimney stands off the centre, toward one corner, as M3's
        // forge icon has it; the flame in its mouth while a job runs.
        let off = Vec3::new(0.55, 0.45, 0.25);
        commands
            .spawn((
                transform,
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                Faded(1.0),
                ForgeView {
                    cell,
                    layer,
                    working,
                    leaving: false,
                },
            ))
            .with_children(|forge| {
                forge.spawn((
                    Mesh3d(looks.chimney.clone()),
                    MeshMaterial3d(looks.iron.clone()),
                    Transform::from_translation(off),
                ));
                forge.spawn((
                    Mesh3d(looks.flame.clone()),
                    MeshMaterial3d(looks.fire.clone()),
                    Transform::from_translation(off + Vec3::Y * 0.42),
                    if working {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    },
                    Flame,
                ));
            });
    }
}

// ---------------------------------------------------------------- capture rig

/// `--pick-wild-ago <days>` (playtest-fixes design 3): a capture instrument.
/// Once the ground round the player is in, every wild plant within 20 m is
/// recorded as picked that many game days ago, the record a pick writes, so
/// a still shows one picked a day ago gone and one picked over two days ago
/// grown back. The capture's save is memory-only.
#[allow(clippy::type_complexity)]
pub fn scripted_pick_wild(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    refresh: Res<pbd_app::planet::LodRefresh>,
    (fine, mut save, farm, sun): (
        Res<PlanetFine>,
        ResMut<WorldSave>,
        Res<FarmConfig>,
        Res<pbd_app::sky::Sun>,
    ),
    mut frames: Local<u32>,
) {
    let Some(days) = launch.pick_wild_ago else {
        return;
    };
    if *frames == u32::MAX || refresh.in_flight_s().is_some() {
        return;
    }
    *frames += 1;
    if *frames < 20 {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    *frames = u32::MAX;
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let up = eye.normalize_or(Vec3::Y);
    let now_s = sun.clock.seconds;
    let picked_s = now_s - days * f64::from(pbd_core::daylight::DAY_S);
    let mut picked = 0;
    for record in fine.set.finest_records() {
        let at = Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y);
        if at.angle_between(up) * planet_radius() > 20.0 {
            continue;
        }
        let cell = record.key();
        let Some(index) = digging::record_of(&fine, cell) else {
            continue;
        };
        let Some(top) = fine.set.columns.column(index).and_then(|c| c.surface()) else {
            continue;
        };
        if wild_at(&fine, &save, &farm, cell, top, now_s).is_none() {
            continue;
        }
        let line = StoredRecord::of(
            WILD_KIND,
            u64::from(cell),
            WILD_SCHEMA,
            &Picked { picked_s },
        );
        if save
            .store(&pbd_core::records::Author::Player(0), vec![line])
            .is_some()
        {
            picked += 1;
        }
    }
    info!("--pick-wild-ago: {picked} wild plants picked {days} game days ago");
}

/// `--gather-around <metres>` (`gather-by-hand`): a measurement instrument
/// for the headless captures, which have no hands. Once the ground round the
/// player is in, every piece of clutter within `metres` is taken through
/// [`gather`], as F takes one, dated a little before now so a still shows it
/// sunk away rather than mid-fade. The capture's save is memory-only.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn scripted_gather(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    refresh: Res<pbd_app::planet::LodRefresh>,
    (fine, mut save, mut slots, sun, scatter): (
        Res<PlanetFine>,
        ResMut<WorldSave>,
        ResMut<super::slots::Hotbar>,
        Res<pbd_app::sky::Sun>,
        Res<pbd_app::config::ScatterSettings>,
    ),
    (mut note, time, mut gained): (ResMut<FarmNote>, Res<Time>, MessageWriter<Gained>),
    mut frames: Local<u32>,
) {
    let Some(metres) = launch.gather_around else {
        return;
    };
    if *frames == u32::MAX || refresh.in_flight_s().is_some() {
        return;
    }
    // A few frames for the fine set round the player to land.
    *frames += 1;
    if *frames < 20 {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    *frames = u32::MAX;
    let up = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation())
        .normalize_or(Vec3::Y);
    let odds = pbd_app::clutter::odds(&scatter);
    // A hundredth of a day ago: long past the sink, far short of regrowth.
    let day = pbd_app::clutter::day_of(sun.clock.seconds) - 0.01;
    let wall_s = time.elapsed_secs();
    let mut taken = 0;
    for record in fine.set.finest_records() {
        let at = Vec3::from_slice(&record.direction_height[..3]).normalize_or(Vec3::Y);
        if at.angle_between(up) * planet_radius() > metres {
            continue;
        }
        for piece in pbd_app::clutter::pieces_of(record, &odds) {
            taken += usize::from(gather(
                &mut save,
                &mut slots,
                record.key(),
                piece.kind,
                day,
                &mut note,
                wall_s,
                &mut gained,
            ));
        }
    }
    info!("scripted gather: took {taken} pieces within {metres} m");
}

/// `--farm` and `--forge` (`farming-and-smelting` task 5.1): a measurement
/// instrument for the headless captures. A capture has no hands, so this
/// does through the same durable paths what a player would: till, sow at
/// staggered world times (so the rows show every stage), turn up a seed,
/// stand a lantern by the field; place a forge and queue two jobs, the first
/// part done. The capture's save is memory-only, so nothing is kept.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn scripted(
    launch: Res<super::Launch>,
    (cameras, frame): (
        Query<(&GlobalTransform, &Camera), With<Camera3d>>,
        Option<Res<pbd_app::planet::PlanetRenderFrame>>,
    ),
    refresh: Res<pbd_app::planet::LodRefresh>,
    (mut fine, mut contact, mut save, mut slots, mut drops, sun): (
        ResMut<PlanetFine>,
        ResMut<PlanetContact>,
        ResMut<WorldSave>,
        ResMut<super::slots::Hotbar>,
        ResMut<Drops>,
        Res<pbd_app::sky::Sun>,
    ),
    (farm, recipes, mut station_at, mut screen, mut note, time, mut gained): (
        Res<FarmConfig>,
        Res<Recipes>,
        ResMut<StationAt>,
        ResMut<Screen>,
        ResMut<FarmNote>,
        Res<Time>,
        MessageWriter<Gained>,
    ),
    (mut done, mut planted): (Local<bool>, MessageWriter<Planted>),
    (net, standing, roads_cfg, planner, pin): (
        Option<ResMut<pbd_app::roads::RoadNet>>,
        Option<ResMut<pbd_app::roads::RoadsStanding>>,
        Option<Res<pbd_app::roads::RoadsSettings>>,
        Option<ResMut<pbd_app::roads::planner::Planner>>,
        Option<ResMut<pbd_app::roads::planner::AimPin>>,
    ),
) {
    if *done
        || launch.capture.is_none()
        || (launch.farm.is_none() && launch.forge.is_none() && launch.paving.is_none())
    {
        return;
    }
    if refresh.in_flight_s().is_some() {
        return;
    }
    // `--hold`'s item is in hand first, so a held seed is sown below.
    if launch
        .hold
        .as_deref()
        .and_then(pbd_core::station::item_named)
        .is_some_and(|item| slots.0.held().map(|s| s.item) != Some(item))
    {
        return;
    }
    let Some((transform, _)) = cameras.iter().find(|(_, c)| c.is_active) else {
        return;
    };
    let eye = pbd_app::render_origin::local_of(frame.as_deref(), transform.translation());
    let up = eye.normalize_or(Vec3::Y);
    let forward = transform.forward().as_vec3();
    let ahead = (forward - up * forward.dot(up)).normalize_or(Vec3::X);
    let right = ahead.cross(up).normalize_or(Vec3::Z);
    // The cell `metres` ahead and `across` to the right: its key and the
    // top solid layer.
    let spot = |fine: &PlanetFine,
                contact: &PlanetContact,
                metres: f32,
                across: f32|
     -> Option<(u32, usize)> {
        let offset = ahead * metres + right * across;
        let angle = offset.length() / planet_radius();
        let direction = (up * angle.cos() + offset.normalize_or(ahead) * angle.sin()).normalize();
        let record = contact.finest_cell(direction)?;
        let key = fine.set.finest_records().get(record)?.key();
        let top = fine.set.columns.column(record)?.surface()?;
        Some((key, top))
    };
    let first = launch
        .farm
        .or(launch.forge)
        .or(launch.paving)
        .unwrap_or(6.0);
    if spot(&fine, &contact, first, 0.0).is_none() {
        return;
    }
    *done = true;
    let now_s = sun.clock.seconds;
    let wall_s = time.elapsed_secs();
    let day = f64::from(pbd_core::daylight::DAY_S);
    macro_rules! world {
        () => {
            &mut Edited {
                fine: &mut fine,
                contact: &mut contact,
                save: &mut save,
                slots: &mut slots,
                drops: &mut drops,
                now_s,
            }
        };
    }
    if let Some(metres) = launch.farm {
        const STEP: f32 = 2.9;
        let mut used = Vec::new();
        let mut ripe = Vec::new();
        for (row, crop) in [Crop::WHEAT, Crop::TURNIP].into_iter().enumerate() {
            for (col, share) in [0.1, 0.4, 0.8, 1.2].into_iter().enumerate() {
                let share = if launch.farm_ripe { 1.2 } else { share };
                let mut across = (col as f32 - 1.5) * STEP;
                let mut found = None;
                for _ in 0..12 {
                    match spot(&fine, &contact, metres + row as f32 * STEP, across) {
                        Some((cell, top)) if !used.contains(&cell) => {
                            found = Some((cell, top));
                            break;
                        }
                        _ => across += 0.5,
                    }
                }
                let Some((cell, top)) = found else { continue };
                used.push(cell);
                let material = digging::material_of(&fine, &save, (cell, top));
                if material.is_some_and(farming::tillable) {
                    apply_edit(world!(), Hands::Till(None), cell, top, Material::Tilled);
                }
                if digging::material_of(&fine, &save, (cell, top)) != Some(Material::Tilled) {
                    warn!("scripted farm: cell {cell} would not till ({material:?})");
                    continue;
                }
                let planted = now_s - share * f64::from(farm.0.of(crop).days) * day;
                let plot = Plot::sown(top as u16, crop, planted);
                save.store_with_hands(plot_record(cell, &plot), PLOT_SCHEMA, &slots.0);
                if share >= 1.0 {
                    ripe.push((cell, plot, crop));
                }
                info!(
                    "scripted farm: {} at cell {cell}, {:.0}% grown",
                    crop.row().name(),
                    share * 100.0
                );
            }
        }
        // A grassy cell tilled before the field, so its seed floats up.
        for across in [0.0, 1.0, -1.0, 2.0] {
            if let Some((cell, top)) = spot(&fine, &contact, metres - 2.4, across)
                && !used.contains(&cell)
                && digging::material_of(&fine, &save, (cell, top))
                    .is_some_and(farming::sprouts_seed)
            {
                let seed = farming::seed_turned_up(cell, place_or_none(&fine, cell, top))
                    .unwrap_or(pbd_core::goods::Good::WHEAT_SEED);
                apply_edit(
                    world!(),
                    Hands::Till(Some(Item::Good(seed))),
                    cell,
                    top,
                    Material::Tilled,
                );
                info!(
                    "scripted farm: tilled grass at cell {cell}, turned up a {}",
                    seed.name()
                );
                // A seed in hand (`--hold chili-seed`) is sown there through
                // the planting rule, its note said (`crop-climate` 3.1).
                if let Some(held) = held_seed(Some(&slots)) {
                    let sown = plant(world!(), cell, top, held, &mut note, wall_s, &mut planted);
                    // Held for the still, which is taken seconds later.
                    let said = note.text.clone();
                    note.say_for(wall_s, said, 600.0);
                    info!(
                        "scripted farm: sowing a held {} on cell {cell}: {}",
                        held.name(),
                        if sown { "sown" } else { "refused" }
                    );
                }
                break;
            }
        }
        // Where the wild plants round the camera are, so a shot can be
        // turned onto one (`--yaw` is the bearing plus the camera's own).
        for (index, record) in fine.set.finest_records().iter().enumerate() {
            let Some(dir) = direction_of(&fine, index) else {
                continue;
            };
            let off = dir * planet_radius() - up * planet_radius();
            let (fwd, side) = (off.dot(ahead), off.dot(right));
            let d = fwd.hypot(side);
            if d > 25.0 {
                continue;
            }
            let Some(top) = fine.set.columns.column(index).and_then(|c| c.surface()) else {
                continue;
            };
            if let Some(crop) = wild_at(&fine, &save, &farm, record.key(), top, now_s) {
                info!(
                    "scripted farm: a wild {} {d:.1} m away, {:.0} degrees right of the view",
                    crop.row().name(),
                    side.atan2(fwd).to_degrees()
                );
            }
        }
        // A street lantern at the field's end, for the night shot.
        if let Some((cell, top)) = spot(&fine, &contact, metres + 0.5 * STEP, 2.0 * STEP) {
            apply_edit(world!(), Hands::Empty, cell, top + 1, Material::LanternPost);
        }
        if launch.farm_harvest {
            for (cell, plot, crop) in ripe {
                let soil = soil_at(&fine, &save, cell, usize::from(plot.layer));
                harvest(
                    &mut save,
                    &mut slots,
                    &farm,
                    (cell, soil),
                    plot,
                    crop,
                    now_s,
                    &mut note,
                    wall_s,
                    &mut gained,
                );
            }
            // And the nearest wild plant within a short walk.
            let mut nearest: Option<(f32, u32, Crop)> = None;
            for (index, record) in fine.set.finest_records().iter().enumerate() {
                let Some(dir) = direction_of(&fine, index) else {
                    continue;
                };
                let d = dir.angle_between(up) * planet_radius();
                if d > 30.0 || nearest.is_some_and(|n| n.0 <= d) {
                    continue;
                }
                let Some(top) = fine.set.columns.column(index).and_then(|c| c.surface()) else {
                    continue;
                };
                if let Some(crop) = wild_at(&fine, &save, &farm, record.key(), top, now_s) {
                    nearest = Some((d, record.key(), crop));
                }
            }
            match nearest {
                Some((d, cell, crop)) => {
                    info!(
                        "scripted farm: picking the wild {} {d:.1} m away",
                        crop.row().name()
                    );
                    pick(
                        &mut save,
                        &mut slots,
                        &farm,
                        cell,
                        crop,
                        now_s,
                        &mut note,
                        wall_s,
                        &mut gained,
                    );
                }
                None => warn!("scripted farm: no wild plant within 30 m"),
            }
        }
    }
    if let Some(metres) = launch.forge {
        let Some((cell, top)) = spot(&fine, &contact, metres, 0.0) else {
            return;
        };
        let layer = top + 1;
        apply_edit(world!(), Hands::Empty, cell, layer, Material::Forge);
        slots.give(Item::Block(Material::Ore), 12);
        slots.give(Item::Good(pbd_core::goods::Good::COAL), 8);
        let at = (cell, layer as u16);
        // The first job three seconds in, the second waiting behind it.
        for at_s in [now_s - 3.0, now_s] {
            super::forge::queue(
                &mut save,
                &mut slots,
                &recipes,
                at,
                "mixed-ore",
                at_s,
                &mut note,
                wall_s,
            );
        }
        if launch.forge_panel {
            station_at.0 = Some(at);
            *screen = Screen::Forge;
        }
        info!("scripted forge at cell {cell} layer {layer}");
    }
    if let Some(metres) = launch.paving {
        use pbd_app::roads::paving;
        // The grinder to the left and the mixer to the right (not for the
        // slope and the bridge, whose roads are the shot).
        let shot_road = launch
            .road_plan
            .as_deref()
            .map(|s| s.strip_prefix("ghost-").unwrap_or(s))
            .is_some_and(|s| s.starts_with("slope") || s.starts_with("bridge"));
        let stations = !shot_road && launch.road_plan.as_deref() != Some("ghost-lamps");
        for (across, material) in [(-3.2, Material::Grinder), (3.2, Material::Mixer)] {
            if !stations {
                continue;
            }
            if let Some((cell, top)) = spot(&fine, &contact, metres, across) {
                apply_edit(world!(), Hands::Empty, cell, top + 1, material);
                info!("scripted paving: a {material:?} at cell {cell}");
            }
        }
        // A road staked from past them along the view by its two ends, as
        // the planner's two clicks do (design 42k), its nearer cells paved.
        let config = *pbd_app::planet::terrain_config();
        let cfg = roads_cfg.map_or_else(pbd_app::roads::load_config, |r| (*r.0).clone());
        let pcfg = paving::load_planner();
        let key_at = |fine: &PlanetFine, contact: &PlanetContact, ahead: f32, across: f32| {
            spot(fine, contact, ahead, across).map(|(cell, _)| cell)
        };
        slots.give(Item::Good(pbd_core::goods::Good::SURVEY_STAKES), 16);
        slots.give(Item::Good(pbd_core::goods::Good::GRAVEL), 12);
        let scene = launch.road_plan.clone();
        let wide = scene.as_deref() == Some("wide");
        // `lamps`: a three-wide dirt road with lamps, staked, paved and its
        // lamp posts built through the paving's own calls (design 42m).
        let lamps = scene.as_deref() == Some("lamps");
        // `ghost-lamps`: that road open in the planner from up the view,
        // nothing staked, so its ghost stands its lamp posts (design 42o).
        let ghost_lamps = scene.as_deref() == Some("ghost-lamps");
        let how = pbd_core::roads::planner::How {
            width: if wide || lamps || ghost_lamps { 3 } else { 1 },
            surface: if lamps || ghost_lamps {
                pbd_core::roads::Surface::Dirt
            } else {
                pbd_core::roads::Surface::Gravel
            },
            lamps: lamps || ghost_lamps,
        };
        if lamps {
            slots.give(Item::Good(pbd_core::goods::Good::LOG), 16);
            slots.give(Item::Block(Material::LanternPost), 16);
        }
        let road = |save: &mut WorldSave, slots: &mut super::slots::Hotbar, a: u32, b: u32| {
            match paving::end_road(save, slots, a, b, how, &|_| false, &config, &cfg, &pcfg) {
                Ok((stakes, cells)) => {
                    info!("scripted road plan: {stakes} stakes, {cells} cells");
                }
                Err(why) => warn!("scripted road plan: refused: {why:?}"),
            }
        };
        // `slope` and `bridge` (design 42m, the captures the handoff owes):
        // the first road of a fan along the view that the planner lays with
        // no red and that climbs (two wide where the ground takes it, else
        // one) or carries a bridge; staked and paved whole through the
        // paving's own calls.
        // `slope:A:B:W` and `bridge:A:B:W` stake that road (cells A to B,
        // width W) as a first run logged it, for a second run from the
        // view it logged.
        // `ghost-slope:A:B:W` and `ghost-bridge:A:B:W` leave that road open
        // in the planner from its far end, nothing staked, stakes in hand, so
        // its ghost runs back to the aim (design 42o).
        if shot_road {
            use pbd_core::roads::planner as core;
            let full = scene.clone().unwrap_or_default();
            let ghost = full.starts_with("ghost-");
            let name = full.strip_prefix("ghost-").unwrap_or(&full).to_string();
            let bridge = name.starts_with("bridge");
            let given: Vec<u32> = name
                .split(':')
                .skip(1)
                .filter_map(|v| v.parse().ok())
                .collect();
            slots.give(Item::Good(pbd_core::goods::Good::GRAVEL), 120);
            slots.give(Item::Good(pbd_core::goods::Good::PLANKS), 120);
            slots.give(Item::Good(pbd_core::goods::Good::LOG), 30);
            // Clear of the world's roads, so the two are not laid together.
            let world: std::collections::BTreeSet<u32> = net
                .as_deref()
                .map(|n| {
                    n.cells
                        .iter()
                        .flat_map(|l| {
                            std::iter::once(l.cell.key)
                                .chain(pbd_core::roads::neighbours(l.cell.key))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut picked = match given[..] {
                [a, b, w] => Some((
                    a,
                    b,
                    core::How {
                        width: w as u8,
                        surface: pbd_core::roads::Surface::Gravel,
                        lamps: false,
                    },
                    0,
                )),
                _ => None,
            };
            'fan: for width in [2u8, 1] {
                if picked.is_some() {
                    break;
                }
                // Up the view from spots across it; for a bridge, from a
                // grid of spots and turned every 30 degrees, to find water a
                // plank bridge spans.
                let mut legs: Vec<((f32, f32), (f32, f32))> = Vec::new();
                for across in [0.0f32, 4.0, -4.0, 8.0, -8.0, 12.0, -12.0, 16.0, -16.0] {
                    for (near, far) in [(3.0f32, 30.0f32), (3.0, 20.0), (8.0, 40.0)] {
                        legs.push(((near, across), (far, across)));
                    }
                }
                if bridge {
                    for near in [3.0f32, 10.0, 18.0, 26.0] {
                        for across in [0.0f32, 8.0, -8.0, 16.0, -16.0, 24.0, -24.0] {
                            for turn in 0..12 {
                                let t = (turn as f32 * 30.0).to_radians();
                                for length in [14.0f32, 22.0] {
                                    legs.push((
                                        (near, across),
                                        (near + t.cos() * length, across + t.sin() * length),
                                    ));
                                }
                            }
                        }
                    }
                }
                for ((near, across), (far, across_far)) in legs {
                    {
                        let (Some(a), Some(b)) = (
                            key_at(&fine, &contact, metres + near, across),
                            key_at(&fine, &contact, metres + far, across_far),
                        ) else {
                            continue;
                        };
                        // Straight along a row, where a wide road climbs.
                        let rows = (far - near).hypot(across_far - across) / 2.833;
                        let b = core::along_row(a, b, rows.round() as i64).unwrap_or(b);
                        let how = core::How {
                            width,
                            surface: pbd_core::roads::Surface::Gravel,
                            lamps: false,
                        };
                        let road =
                            core::PlanRoad::new(core::stake_line(a, b, pcfg.max_segment), how);
                        // As the planner asks: a standing tree refuses a cell.
                        let tree =
                            |k: u32| pbd_app::roads::planner::tree_on(&fine, &contact, &save, 4, k);
                        let laid = {
                            let ground = paving::stake_ground(&config, &save.edits, &save.yields);
                            core::lay(&road, &ground, &tree, &pcfg, cfg.ford_depth_m)
                        };
                        let wanted = if bridge {
                            laid.iter().any(|c| c.deck.is_some())
                        } else {
                            laid.iter()
                                .filter(|c| c.lane == 0 && c.up.is_some())
                                .count()
                                >= 2
                        };
                        let apart = laid.iter().all(|c| !world.contains(&c.key));
                        if core::first_clash(&laid).is_none() && wanted && apart {
                            picked = Some((a, b, how, laid.len()));
                            break 'fan;
                        }
                    }
                }
            }
            match picked {
                Some((a, b, how, n)) => {
                    info!(
                        "scripted road plan: {} {n} cells, width {}",
                        scene.as_deref().unwrap_or(""),
                        how.width
                    );
                    // Where to stand for the shot: on its first stake's cell,
                    // 1.5 m back from the stake, facing along it (`--yaw` as
                    // the roads' log gives it).
                    if let (Some(ca), Some(cb)) =
                        (pbd_core::roads::centre(a), pbd_core::roads::centre(b))
                    {
                        let along = (cb - ca - ca * (cb - ca).dot(ca)).normalize_or_zero();
                        let kind = if bridge { "bridge" } else { "slope" };
                        // On foot on its first cell, and from over the
                        // ground 14 m back (`--view column`).
                        for (what, back_m) in [("view", 1.5f32), ("overview", 14.0)] {
                            let back = (ca - along * (back_m / config.radius_m)).normalize();
                            // `--yaw` as the launch reads it back
                            // (`place::yaw_of`, its tested inverse).
                            let yaw = pbd_app::place::yaw_of(back, along).to_degrees();
                            let (lat, lon) = pbd_app::place::at_flag(back);
                            info!(
                                "scripted road {what}: --at {lat:.5} {lon:.5} --yaw {yaw:.1} --road-plan {kind}:{a}:{b}:{}",
                                how.width
                            );
                        }
                    }
                    if ghost {
                        // Started from its near end and the aim held on its
                        // far end, the way round it was checked (a bridge is
                        // laid from the bank it starts on), so the ghost is
                        // the road checked here, wherever the eye looks.
                        if let Some(mut planner) = planner {
                            planner.how = how;
                            planner.start = Some(a);
                        }
                        if let Some(mut pin) = pin {
                            pin.0 = Some(b);
                        }
                        if let Some(i) = (0..10).find(|&i| {
                            slots.get(i).map(|s| s.item)
                                == Some(Item::Good(pbd_core::goods::Good::SURVEY_STAKES))
                        }) {
                            slots.select(i);
                        }
                        return;
                    }
                    match paving::end_road(
                        &mut save,
                        &mut slots,
                        a,
                        b,
                        how,
                        &|_| false,
                        &config,
                        &cfg,
                        &pcfg,
                    ) {
                        Ok(_) => {
                            let plans = pbd_core::roads::planner::plans(&save.records);
                            let keys: Vec<u32> = plans
                                .values()
                                .flat_map(|p| &p.roads)
                                .flat_map(|r| {
                                    let ground =
                                        paving::stake_ground(&config, &save.edits, &save.yields);
                                    core::lay(r, &ground, &|_| false, &pcfg, cfg.ford_depth_m)
                                })
                                .map(|c| c.key)
                                .collect();
                            for key in keys {
                                if let Err(why) =
                                    paving::pave(&mut save, &mut slots, key, &config, &cfg, &pcfg)
                                {
                                    warn!("scripted paving: cell {key} not paved: {why:?}");
                                }
                            }
                        }
                        Err(why) => warn!("scripted road plan: refused: {why:?}"),
                    }
                }
                None => warn!("scripted road plan: no {:?} road in the fan", scene),
            }
            // An empty hand, so the view is the walker's own.
            if let Some(i) = (0..10).find(|&i| slots.get(i).is_none()) {
                slots.select(i);
            }
            if let (Some(mut net), Some(mut standing)) = (net, standing) {
                paving::restand(&save, &mut net, &mut standing);
            }
            return;
        }
        let (start, end) = (
            key_at(&fine, &contact, metres + 3.0, 0.0),
            key_at(&fine, &contact, metres + 34.0, 0.0),
        );
        if let (Some(a), Some(b)) = (start, end) {
            // `wide` stakes nothing: its road is the open one below, so its
            // ghost shows which lanes the ground allows.
            if lamps {
                // Straight along a row of the lattice, where a wide road
                // may climb (design 42m).
                let b = pbd_core::roads::planner::along_row(a, b, 11).unwrap_or(b);
                road(&mut save, &mut slots, a, b);
                if pbd_core::roads::planner::plans(&save.records).is_empty() {
                    // Ground no wide road takes here: one wide, lamps on.
                    let one = pbd_core::roads::planner::How { width: 1, ..how };
                    if let Err(why) = paving::end_road(
                        &mut save,
                        &mut slots,
                        a,
                        b,
                        one,
                        &|_| false,
                        &config,
                        &cfg,
                        &pcfg,
                    ) {
                        warn!("scripted road plan: refused one wide too: {why:?}");
                    }
                }
            } else if !wide && !ghost_lamps {
                road(&mut save, &mut slots, a, b);
            }
            let plans = pbd_core::roads::planner::plans(&save.records);
            let first = plans.values().flat_map(|p| p.roads.first()).next().cloned();
            match scene.as_deref() {
                None => {
                    if let Some(first) = &first {
                        for &key in first.centre().iter().take(6) {
                            if let Err(why) =
                                paving::pave(&mut save, &mut slots, key, &config, &cfg, &pcfg)
                            {
                                warn!("scripted paving: cell {key} not paved: {why:?}");
                            }
                        }
                    }
                }
                Some("lamps") => {
                    if let Some(first) = &first {
                        let ground = paving::stake_ground(&config, &save.edits, &save.yields);
                        let keys: Vec<u32> = pbd_core::roads::planner::lay(
                            first,
                            &ground,
                            &|_| false,
                            &pcfg,
                            cfg.ford_depth_m,
                        )
                        .iter()
                        .map(|c| c.key)
                        .collect();
                        drop(ground);
                        for key in keys {
                            if let Err(why) =
                                paving::pave(&mut save, &mut slots, key, &config, &cfg, &pcfg)
                            {
                                warn!("scripted paving: cell {key} not paved: {why:?}");
                                continue;
                            }
                            match paving::build_lamps(&mut save, &mut slots, key, &config, &cfg) {
                                Ok(made) => pbd_app::economy::road_jobs::into_tier(
                                    &made,
                                    &save,
                                    &mut fine,
                                    &mut contact,
                                ),
                                Err(why) => warn!("scripted lamps: {why:?}"),
                            }
                        }
                    }
                }
                Some("stake") | Some("erased") => {
                    let mid = first.as_ref().map(|r| r.centre()[r.centre().len() / 2]);
                    if let (Some(mid), Some(side)) =
                        (mid, key_at(&fine, &contact, metres + 22.0, 16.0))
                    {
                        road(&mut save, &mut slots, mid, side);
                        if scene.as_deref() == Some("erased")
                            && let Err(why) = paving::erase_road(
                                &mut save, &mut slots, side, &config, &cfg, &pcfg,
                            )
                        {
                            warn!("scripted eraser: refused: {why:?}");
                        }
                    }
                }
                _ => {}
            }
            // Stakes in hand, and for `two` an open start, so the ghost
            // follows the aim from it.
            let held = (0..10).find(|&i| {
                slots.get(i).map(|s| s.item)
                    == Some(Item::Good(pbd_core::goods::Good::SURVEY_STAKES))
            });
            if scene.is_some()
                && let Some(i) = held
            {
                slots.select(i);
            }
            match (planner, scene.as_deref()) {
                (Some(mut planner), Some("two")) => {
                    planner.start = key_at(&fine, &contact, metres + 1.0, -3.0);
                }
                // A three-wide road open from far up the view: its ghost
                // runs back to the aim.
                (Some(mut planner), Some("wide")) => {
                    planner.how = how;
                    planner.start = Some(b);
                }
                // Along a row, where a wide road may climb, as `lamps` is:
                // three wide where the planner lays it with no red, else
                // one, the aim held on its near end.
                (Some(mut planner), Some("ghost-lamps")) => {
                    use pbd_core::roads::planner as core;
                    let b = core::along_row(a, b, 11).unwrap_or(b);
                    let ground = paving::stake_ground(&config, &save.edits, &save.yields);
                    let clear = |how: core::How| {
                        let road =
                            core::PlanRoad::new(core::stake_line(b, a, pcfg.max_segment), how);
                        let laid = core::lay(&road, &ground, &|_| false, &pcfg, cfg.ford_depth_m);
                        core::first_clash(&laid).is_none()
                    };
                    planner.how = if clear(how) {
                        how
                    } else {
                        core::How { width: 1, ..how }
                    };
                    info!("scripted ghost lamps: width {}", planner.how.width);
                    planner.start = Some(b);
                    if let Some(mut pin) = pin {
                        pin.0 = Some(a);
                    }
                }
                _ => {}
            }
        }
        if let (Some(mut net), Some(mut standing)) = (net, standing) {
            paving::restand(&save, &mut net, &mut standing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every crop's four stage sprites are on disk, 32 px square, and the
    /// forge's flame too.
    /// `crop-watering` 6: a climate refusal names the climates the seed
    /// needs, plainly.
    #[test]
    fn a_climate_refusal_names_the_climates_the_seed_needs() {
        let say =
            |crop| tr_with("farm.wrong_climate", &[("climates", &climates_of(crop))]).to_string();
        assert_eq!(say(Crop::CHILI), "Needs a hot climate");
        assert_eq!(say(Crop::TURNIP), "Needs a temperate or cold climate");
        assert_eq!(
            tr("farm.seeds_need_tilled").to_string(),
            "Till the ground first"
        );
    }

    #[test]
    fn every_stage_has_its_sprite() {
        let assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        for crop in Crop::all() {
            for stage in [Stage::Sown, Stage::Sprout, Stage::Growing, Stage::Ripe] {
                let path = assets.join(stage_sprite(crop, stage));
                assert!(path.exists(), "{}", path.display());
            }
        }
        assert!(assets.join("items/crops/flame.png").exists());
    }

    /// Every good's icon is on disk.
    #[test]
    fn every_good_has_its_icon() {
        let assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
        for good in pbd_core::goods::Good::all() {
            assert!(assets.join(good.icon()).exists(), "{}", good.icon());
        }
    }

    /// The clumps mesh is three pairs of quads with up normals.
    #[test]
    fn a_crop_is_three_crossed_clumps() {
        let mesh = clumps_mesh(1.0, 0.5);
        assert_eq!(mesh.count_vertices(), 3 * 2 * 4);
    }

    /// A ray meets an upright cylinder through its side and, looked down
    /// onto, through its top; past it or beside it, not at all.
    #[test]
    fn a_ray_meets_a_plant_by_its_side_and_its_top() {
        let (base, up) = (Vec3::ZERO, Vec3::Y);
        let shape = (0.5, 1.0);
        let side = ray_meets_upright(Vec3::new(-3.0, 0.5, 0.0), Vec3::X, base, up, shape, 5.0);
        assert!((side.unwrap() - 2.5).abs() < 1e-4);
        let top = ray_meets_upright(Vec3::new(0.0, 3.0, 0.0), -Vec3::Y, base, up, shape, 5.0);
        assert!((top.unwrap() - 2.0).abs() < 1e-4);
        assert!(
            ray_meets_upright(Vec3::new(-3.0, 1.5, 0.0), Vec3::X, base, up, shape, 5.0).is_none()
        );
        assert!(
            ray_meets_upright(Vec3::new(-3.0, 0.5, 0.0), Vec3::X, base, up, shape, 2.0).is_none()
        );
    }

    /// The eye on the grass 2 m past a sprout passes over it: a sprout is
    /// found by its own small shape, not the ripe crop's (playtest
    /// 2026-11-28, "Check frost kale" with the crosshair on the grass).
    #[test]
    fn a_ray_to_the_grass_past_a_sprout_passes_over_it() {
        let (base, up) = (Vec3::new(1.8, 0.0, 0.0), Vec3::Y);
        let eye = Vec3::new(0.0, 1.7, 0.0);
        let look = (Vec3::new(3.8, 0.0, 0.0) - eye).normalize();
        let meets = |stage| ray_meets_upright(eye, look, base, up, crop_shape(stage), 5.0);
        assert!(meets(Stage::Sprout).is_none());
        assert!(meets(Stage::Sown).is_none());
        assert!(
            meets(Stage::Ripe).is_some(),
            "a ripe crop stands in the way"
        );
        let heights =
            [Stage::Sown, Stage::Sprout, Stage::Growing, Stage::Ripe].map(|s| crop_shape(s).1);
        assert!(heights.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(crop_shape(Stage::Ripe), CROP_SHAPE_M);
    }

    /// A grassy cell and where to look at it from: its cell, its top layer,
    /// its up, the base of a plant on it, and an eye 1.6 m off.
    type Spot = (u32, usize, Vec3, Vec3, Vec3);

    /// Grassy, level cells round the fields spawn, each with a place to
    /// stand 1.6 m off it at the same height: (cell, top layer, up, the
    /// plant's base, where the eye stands).
    fn grassy_spots(fine: &PlanetFine, anchor: Vec3) -> Vec<Spot> {
        let mut spots: Vec<(f32, Spot)> = fine
            .set
            .finest_records()
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                let column = fine.set.columns.column(index)?;
                let top = column.surface()?;
                if !farming::sprouts_seed(column.material(top))
                    || column.material(top + 1) != Material::Air
                {
                    return None;
                }
                let up = Vec3::from_slice(&record.direction_height[..3]).normalize();
                let ground = planet_radius() + column::layer_altitude(top) + 1.0;
                let base = up * ground;
                let east = Vec3::Y.cross(up).normalize();
                let stand = (base + east * 1.6).normalize();
                let height = pbd_app::planet::surface_height(stand);
                ((planet_radius() + height - ground).abs() < 0.3).then(|| {
                    let eye = stand * (planet_radius() + height + pbd_app::walking::EYE_HEIGHT);
                    (up.distance(anchor), (record.key(), top, up, base, eye))
                })
            })
            .collect();
        spots.sort_by(|a, b| a.0.total_cmp(&b.0));
        spots.into_iter().map(|(_, spot)| spot).collect()
    }

    /// Interact on F (owner, 2026-11-16: "I should be able to harvest
    /// plants by pressing F on them"): looking at a ripe crop's leaves, or a
    /// wild plant's, through the real input path - the farm's offer, the
    /// prompt's resolve, F, `use_key` - names it in the prompt, and F
    /// harvests the crop and picks the plant into the pack and the save.
    /// The plant is found by its own shape: the block the eye ray meets is
    /// the ground beyond it.
    #[test]
    fn f_harvests_a_ripe_crop_and_picks_a_wild_plant() {
        use bevy::time::TimeUpdateStrategy;
        use pbd_app::interact::{InteractSet, resolve};
        use std::time::Duration;
        let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
            "--walk".into(),
            "--spawn".into(),
            "fields".into(),
        ]));
        let (fine, contact) = pbd_app::planet::test_ground(anchor);
        let farm = FarmConfig::default();
        let mut save = WorldSave::memory_only();
        let spots = grassy_spots(&fine, anchor);
        let wild = *spots
            .iter()
            .find(|(cell, top, ..)| wild_at(&fine, &save, &farm, *cell, *top, 0.0).is_some())
            .expect("a wild plant near the fields spawn");
        let sown = *spots
            .iter()
            .find(|(cell, top, ..)| {
                *cell != wild.0 && wild_at(&fine, &save, &farm, *cell, *top, 0.0).is_none()
            })
            .expect("a grassy cell to sow");
        let hotbar = super::super::slots::Hotbar::restore(&mut save);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(fine)
            .insert_resource(contact)
            .insert_resource(save)
            .insert_resource(hotbar)
            .insert_resource(farm)
            .insert_resource(pbd_app::walking::WalkingReadout {
                active: true,
                captured: true,
                ..default()
            })
            .insert_resource(pbd_app::sky::Sun::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Aim>()
            .init_resource::<Screen>()
            .init_resource::<pbd_app::fish::ToolSlot>()
            .init_resource::<Drops>()
            .init_resource::<FarmNote>()
            .init_resource::<StationAt>()
            .init_resource::<Interact>()
            .add_message::<Gained>()
            .add_message::<Planted>()
            .add_message::<pbd_app::missions::Did>()
            .configure_sets(
                PostUpdate,
                (InteractSet::Offer, InteractSet::Resolve).chain(),
            )
            .add_systems(Update, use_key)
            .add_systems(
                PostUpdate,
                (
                    offer.in_set(InteractSet::Offer),
                    resolve.in_set(InteractSet::Resolve),
                ),
            );
        // Till and sow the crop's cell, sown long enough ago to be ripe.
        {
            let world = app.world_mut();
            let now_s = world.resource::<pbd_app::sky::Sun>().clock.seconds;
            world.resource_scope(|world, mut fine: Mut<PlanetFine>| {
                world.resource_scope(|world, mut contact: Mut<PlanetContact>| {
                    world.resource_scope(|world, mut save: Mut<WorldSave>| {
                        world.resource_scope(
                            |world, mut slots: Mut<super::super::slots::Hotbar>| {
                                let mut drops = world.resource_mut::<Drops>();
                                let tilled = apply_edit(
                                    &mut Edited {
                                        fine: &mut fine,
                                        contact: &mut contact,
                                        save: &mut save,
                                        slots: &mut slots,
                                        drops: &mut drops,
                                        now_s,
                                    },
                                    Hands::Till(None),
                                    sown.0,
                                    sown.1,
                                    Material::Tilled,
                                );
                                assert!(tilled.is_some(), "the cell is tilled");
                                let plot = Plot::sown(sown.1 as u16, Crop::WHEAT, now_s - 1.0e8);
                                assert!(save.store_with_hands(
                                    plot_record(sown.0, &plot),
                                    PLOT_SCHEMA,
                                    &slots.0
                                ));
                            },
                        );
                    });
                });
            });
        }
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), Camera::default(), Transform::default()))
            .id();
        // Stand 1.6 m off a plant and look at its leaves, 0.9 m up: the ray goes on to the ground two metres past it, outside its cell.
        let look_at = |app: &mut App, (_, _, up, base, eye): Spot| {
            let at = Transform::from_translation(eye).looking_at(base + up * 0.9, up);
            app.world_mut()
                .entity_mut(camera)
                .insert((at, GlobalTransform::from(at)));
            let look = at.forward().as_vec3();
            let target = {
                let world = app.world();
                let (fine, contact) = (
                    world.resource::<PlanetFine>(),
                    world.resource::<PlanetContact>(),
                );
                pbd_core::aim::march(eye, look, |p| digging::sample_at(fine, contact, p))
            };
            app.world_mut().resource_mut::<Aim>().target = target;
            for _ in 0..3 {
                app.update();
            }
            target
        };
        let press_f = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyF);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyF);
            keys.clear();
        };
        let carried = |app: &App, good: pbd_core::goods::Good| {
            app.world()
                .resource::<super::super::slots::Hotbar>()
                .0
                .count(Item::Good(good))
        };

        // The ripe wheat.
        let target = look_at(&mut app, sown);
        let world = app.world();
        let plant = {
            let (eye, look) = {
                let t = world.get::<GlobalTransform>(camera).unwrap();
                (t.translation(), t.forward().as_vec3())
            };
            plant_on_ray(
                world.resource::<PlanetFine>(),
                world.resource::<WorldSave>(),
                world.resource::<FarmConfig>(),
                eye,
                look,
                0.0,
            )
            .expect("the ray meets the wheat")
        };
        assert_eq!(plant.cell, sown.0);
        assert!(
            target.is_none_or(|t| t.dig.cell != sown.0 && t.distance > plant.distance),
            "the block the ray meets is beyond the plant: {target:?}"
        );
        assert_eq!(
            world.resource::<Interact>().now.as_ref().map(Offer::words),
            Some(Localized::verbatim("Harvest wheat"))
        );
        press_f(&mut app);
        let save = app.world().resource::<WorldSave>();
        assert_eq!(
            plot_at(save, sown.0).and_then(|p| p.crop),
            None,
            "the plot is saved bare"
        );
        assert!(
            carried(&app, Crop::WHEAT.row().produce) > 0,
            "wheat in the pack"
        );

        // The wild plant.
        look_at(&mut app, wild);
        let crop = {
            let world = app.world();
            farm_act(
                world.resource::<PlanetFine>(),
                world.resource::<WorldSave>(),
                world.resource::<FarmConfig>(),
                None,
                Some(PlantHit {
                    cell: wild.0,
                    layer: wild.1,
                    distance: 1.0,
                }),
                None,
                false,
                0.0,
                4,
            )
        };
        let Some(FarmAct::Wild { crop, .. }) = crop else {
            panic!("a wild plant: {crop:?}");
        };
        assert_eq!(
            app.world()
                .resource::<Interact>()
                .now
                .as_ref()
                .map(Offer::words),
            Some(tr_with(
                "interact.act.pick_wild",
                &[("thing", &crop.row().name())]
            ))
        );
        let seeds = carried(&app, crop.row().seed);
        press_f(&mut app);
        let save = app.world().resource::<WorldSave>();
        assert!(
            save.records.get(WILD_KIND, u64::from(wild.0)).is_some(),
            "the picked plant is in the save"
        );
        assert!(
            carried(&app, crop.row().seed) > seeds,
            "its seeds in the pack"
        );
        // Nothing left to do there: the prompt goes after its hold.
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(app.world().resource::<Interact>().now, None);
    }

    /// `crop-water` design 11 (owner, 2026-12-05: "when I have bucket
    /// selected, F should be for watering it (without dumping whole
    /// bucket)"): through the real offer, prompt and F path, a bucket of
    /// water aimed at a growing wheat offers "Water wheat" with the
    /// waterings it holds; F waters that one plot and leaves water in the
    /// bucket, no block placed; ten waterings empty it; and the empty bucket
    /// still offers the watering and says plainly that it is empty, changing
    /// nothing.
    #[test]
    fn f_with_a_bucket_waters_a_crop_a_tenth_at_a_time() {
        water_a_tenth_at_a_time(Good::WATER_BUCKET, Good::BUCKET, "The bucket is empty");
    }

    /// `crop-water` design 12 (owner, 2026-12-05: "a watering bucket thing
    /// too, so the player can't spill it all over"): the watering can, through
    /// the same offer, prompt and F path, waters a crop as the bucket does,
    /// places no water, counts down its own waterings and is an empty can at
    /// the last, which then says so; its record is the can's, the bucket's
    /// untouched.
    #[test]
    fn f_with_a_watering_can_waters_a_crop_and_never_spills() {
        water_a_tenth_at_a_time(
            Good::FULL_WATERING_CAN,
            Good::WATERING_CAN,
            "The can is empty",
        );
    }

    /// The bucket's and the can's F watering, from `full` to `empty`.
    fn water_a_tenth_at_a_time(full: Good, empty: Good, empty_says: &str) {
        use bevy::time::TimeUpdateStrategy;
        use pbd_app::interact::{InteractSet, resolve};
        use std::time::Duration;
        let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
            "--walk".into(),
            "--spawn".into(),
            "fields".into(),
        ]));
        let (fine, contact) = pbd_app::planet::test_ground(anchor);
        let farm = FarmConfig::default();
        let mut save = WorldSave::memory_only();
        let spots = grassy_spots(&fine, anchor);
        let sown = *spots
            .iter()
            .find(|(cell, top, ..)| wild_at(&fine, &save, &farm, *cell, *top, 0.0).is_none())
            .expect("a grassy cell to sow");
        let now_s = pbd_app::sky::Sun::default().clock.seconds;
        assert!(save.open_crop_water(now_s - 3600.0).is_some());
        let mut hotbar = super::super::slots::Hotbar::restore(&mut save);
        let at = hotbar.0.selected();
        hotbar.0.set(
            at,
            Some(pbd_core::inventory::Stack::new(Item::Good(full), 1)),
        );
        let (vessel, _) = Vessel::of(full).expect("a vessel");
        let waterings = vessel.waterings(&farm.0);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(fine)
            .insert_resource(contact)
            .insert_resource(save)
            .insert_resource(hotbar)
            .insert_resource(farm)
            .insert_resource(pbd_app::walking::WalkingReadout {
                active: true,
                captured: true,
                ..default()
            })
            .insert_resource(pbd_app::sky::Sun::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Aim>()
            .init_resource::<Screen>()
            .init_resource::<pbd_app::fish::ToolSlot>()
            .init_resource::<Drops>()
            .init_resource::<FarmNote>()
            .init_resource::<StationAt>()
            .init_resource::<Interact>()
            .add_message::<Gained>()
            .add_message::<Planted>()
            .add_message::<pbd_app::missions::Did>()
            .configure_sets(
                PostUpdate,
                (InteractSet::Offer, InteractSet::Resolve).chain(),
            )
            .add_systems(Update, use_key)
            .add_systems(
                PostUpdate,
                (
                    offer.in_set(InteractSet::Offer),
                    resolve.in_set(InteractSet::Resolve),
                ),
            );
        // Till the cell once; `sow` puts a freshly sown wheat on it, damp
        // but not full (`sown_moisture`), so it can take water.
        {
            let world = app.world_mut();
            world.resource_scope(|world, mut fine: Mut<PlanetFine>| {
                world.resource_scope(|world, mut contact: Mut<PlanetContact>| {
                    world.resource_scope(|world, mut save: Mut<WorldSave>| {
                        world.resource_scope(
                            |world, mut slots: Mut<super::super::slots::Hotbar>| {
                                let mut drops = world.resource_mut::<Drops>();
                                let tilled = apply_edit(
                                    &mut Edited {
                                        fine: &mut fine,
                                        contact: &mut contact,
                                        save: &mut save,
                                        slots: &mut slots,
                                        drops: &mut drops,
                                        now_s,
                                    },
                                    Hands::Till(None),
                                    sown.0,
                                    sown.1,
                                    Material::Tilled,
                                );
                                assert!(tilled.is_some(), "the cell is tilled");
                            },
                        );
                    });
                });
            });
        }
        let sow = |app: &mut App| {
            let world = app.world_mut();
            world.resource_scope(|world, mut save: Mut<WorldSave>| {
                let slots = world.resource::<super::super::slots::Hotbar>();
                let plot = Plot::sown(sown.1 as u16, Crop::WHEAT, now_s - 60.0);
                assert!(save.store_with_hands(plot_record(sown.0, &plot), PLOT_SCHEMA, &slots.0));
            });
        };
        sow(&mut app);
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), Camera::default(), Transform::default()))
            .id();
        let (_, _, up, base, eye) = sown;
        let at = Transform::from_translation(eye).looking_at(base + up * 0.1, up);
        app.world_mut()
            .entity_mut(camera)
            .insert((at, GlobalTransform::from(at)));
        let target = {
            let world = app.world();
            let (fine, contact) = (
                world.resource::<PlanetFine>(),
                world.resource::<PlanetContact>(),
            );
            pbd_core::aim::march(eye, at.forward().as_vec3(), |p| {
                digging::sample_at(fine, contact, p)
            })
        };
        assert_eq!(
            target.map(|t| t.dig.cell),
            Some(sown.0),
            "aimed at the plot"
        );
        app.world_mut().resource_mut::<Aim>().target = target;
        let settle = |app: &mut App| {
            for _ in 0..3 {
                app.update();
            }
        };
        let prompt = |app: &App| {
            app.world().resource::<Interact>().now.as_ref().map(|o| {
                (
                    o.words().to_string(),
                    o.detail.as_ref().map(|d| d.to_string()),
                )
            })
        };
        let press_f = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyF);
            app.update();
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release(KeyCode::KeyF);
            keys.clear();
        };
        let in_hand = |app: &App| {
            app.world()
                .resource::<super::super::slots::Hotbar>()
                .0
                .held()
                .map(|s| s.item)
        };
        let moisture = |app: &App| {
            let world = app.world();
            let save = world.resource::<WorldSave>();
            let fine = world.resource::<PlanetFine>();
            let farm = world.resource::<FarmConfig>();
            let plot = plot_at(save, sown.0).expect("the plot");
            let soil = soil_at(fine, save, sown.0, usize::from(plot.layer));
            plot.growth(&farm.0, soil, now_s).expect("a crop").moisture
        };
        let placed = |app: &App| app.world().resource::<WorldSave>().edits.all().len();

        settle(&mut app);
        let all = waterings.to_string();
        let left = |n: u8| format!("{n} of {all} left");
        assert_eq!(
            prompt(&app),
            Some(("Water wheat".to_string(), Some(left(waterings))))
        );
        let (dry, edits) = (moisture(&app), placed(&app));
        press_f(&mut app);
        assert!(moisture(&app) > dry, "the plot is watered");
        assert_eq!(placed(&app), edits, "no water block is placed");
        assert_eq!(
            in_hand(&app),
            Some(Item::Good(full)),
            "water is left in the bucket"
        );
        settle(&mut app);
        sow(&mut app);
        settle(&mut app);
        assert_eq!(
            prompt(&app).and_then(|p| p.1),
            Some(left(waterings - 1)),
            "one watering used"
        );
        // The rest of the bucket, a fresh dry plot each time.
        for n in 2..=waterings {
            sow(&mut app);
            settle(&mut app);
            press_f(&mut app);
            let want = if n < waterings { full } else { empty };
            assert_eq!(in_hand(&app), Some(Item::Good(want)), "after {n} waterings");
        }
        // Empty: the prompt still offers the watering and says why not; F
        // changes nothing.
        sow(&mut app);
        settle(&mut app);
        assert_eq!(
            prompt(&app),
            Some(("Water wheat".to_string(), Some(empty_says.to_string())))
        );
        let dry = moisture(&app);
        let edits = placed(&app);
        press_f(&mut app);
        assert_eq!(moisture(&app), dry, "an empty vessel waters nothing");
        assert_eq!(placed(&app), edits, "no water block is ever placed");
        let other = match vessel {
            Vessel::Bucket => Vessel::Can,
            Vessel::Can => Vessel::Bucket,
        };
        assert_eq!(
            pbd_app::survival::places::vessel_used(app.world().resource::<WorldSave>(), other),
            Default::default(),
            "the other vessel's count is its own"
        );
        assert_eq!(in_hand(&app), Some(Item::Good(empty)));
        assert_eq!(
            app.world().resource::<FarmNote>().text,
            empty_says.to_uppercase()
        );
    }

    /// F on the ground clutter (`gather-by-hand`; owner, 2026-11-16: "if I
    /// see like a shrub or something I should be able press F to collect
    /// it. same with a rock"): standing by a piece the draw puts down and
    /// looking at it, through the real input path, the prompt offers it and
    /// F takes its goods into the pack, a `clutter` record into the save,
    /// and the piece off the ground, so it is not offered again.
    #[test]
    fn f_gathers_a_stone_or_fibre_from_the_ground_clutter() {
        use bevy::time::TimeUpdateStrategy;
        use pbd_app::interact::{InteractSet, resolve};
        use std::time::Duration;
        let anchor = super::super::spawn_direction(&super::super::Launch::parse(&[
            "--walk".into(),
            "--spawn".into(),
            "fields".into(),
        ]));
        let (fine, contact) = pbd_app::planet::test_ground(anchor);
        let scatter = pbd_app::config::ScatterSettings::default();
        let odds = pbd_app::clutter::odds(&scatter);
        // The nearest pebble and the nearest fibre-giver on dry, level
        // ground, each with a place to stand 1.4 m off it.
        let mut found: Vec<(f32, u32, pbd_core::scatter::Piece, Vec3)> = Vec::new();
        for record in fine.set.finest_records() {
            let up = Vec3::from_slice(&record.direction_height[..3]).normalize();
            let d = up.distance(anchor) * planet_radius();
            if d > 120.0 {
                continue;
            }
            for piece in pbd_app::clutter::pieces_of(record, &odds) {
                let east = Vec3::Y.cross(up).normalize();
                let stand = (piece.seat + east * 1.4).normalize();
                let height = pbd_app::planet::surface_height(stand);
                if height < 0.5 || (planet_radius() + height - piece.seat.length()).abs() > 0.3 {
                    continue;
                }
                let eye = stand * (planet_radius() + height + pbd_app::walking::EYE_HEIGHT);
                found.push((d, record.key(), piece, eye));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pebble = *found
            .iter()
            .find(|f| f.2.kind == pbd_core::scatter::Kind::Pebble)
            .expect("a pebble near the fields spawn");
        let fibre = *found
            .iter()
            .find(|f| f.2.kind != pbd_core::scatter::Kind::Pebble)
            .expect("a bush, shrub or fern near the fields spawn");
        let mut save = WorldSave::memory_only();
        let hotbar = super::super::slots::Hotbar::restore(&mut save);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .insert_resource(fine)
            .insert_resource(contact)
            .insert_resource(save)
            .insert_resource(hotbar)
            .insert_resource(FarmConfig::default())
            .insert_resource(scatter)
            .insert_resource(pbd_app::walking::WalkingReadout {
                active: true,
                captured: true,
                ..default()
            })
            .insert_resource(pbd_app::sky::Sun::default())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Aim>()
            .init_resource::<Screen>()
            .init_resource::<pbd_app::fish::ToolSlot>()
            .init_resource::<Drops>()
            .init_resource::<FarmNote>()
            .init_resource::<StationAt>()
            .init_resource::<Interact>()
            .add_message::<Gained>()
            .add_message::<Planted>()
            .add_message::<pbd_app::missions::Did>()
            .configure_sets(
                PostUpdate,
                (InteractSet::Offer, InteractSet::Resolve).chain(),
            )
            .add_systems(Update, use_key)
            .add_systems(
                PostUpdate,
                (
                    offer.in_set(InteractSet::Offer),
                    resolve.in_set(InteractSet::Resolve),
                ),
            );
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), Camera::default(), Transform::default()))
            .id();
        let carried = |app: &App, code: &str| {
            app.world()
                .resource::<super::super::slots::Hotbar>()
                .0
                .count(Item::Good(pbd_core::goods::Good::by_code(code).unwrap()))
        };
        for (_, key, piece, eye) in [pebble, fibre] {
            let up = piece.seat.normalize();
            let at = Transform::from_translation(eye).looking_at(piece.centre, up);
            app.world_mut()
                .entity_mut(camera)
                .insert((at, GlobalTransform::from(at)));
            let look = at.forward().as_vec3();
            let target = {
                let world = app.world();
                let (fine, contact) = (
                    world.resource::<PlanetFine>(),
                    world.resource::<PlanetContact>(),
                );
                pbd_core::aim::march(eye, look, |p| digging::sample_at(fine, contact, p))
            };
            app.world_mut().resource_mut::<Aim>().target = target;
            for _ in 0..3 {
                app.update();
            }
            let (code, count) = piece.kind.gives();
            let name = pbd_core::goods::Good::by_code(code).unwrap().name();
            assert_eq!(
                app.world()
                    .resource::<Interact>()
                    .now
                    .as_ref()
                    .map(Offer::words),
                Some(tr_with("interact.act.gather", &[("thing", &name)])),
                "{:?} at cell {key}",
                piece.kind
            );
            let before = carried(&app, code);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyF);
            app.update();
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.release(KeyCode::KeyF);
                keys.clear();
            }
            assert_eq!(
                carried(&app, code),
                before + u32::from(count),
                "{code} in the pack"
            );
            let world = app.world();
            let save = world.resource::<WorldSave>();
            let day = pbd_app::clutter::day_of(world.resource::<pbd_app::sky::Sun>().clock.seconds);
            assert!(
                pbd_app::clutter::taken_at(save, key).gone(piece.kind, day),
                "the take is in the save"
            );
            let again = pbd_app::clutter::clutter_on_ray(
                world.resource::<PlanetFine>(),
                save,
                &odds,
                day,
                eye,
                look,
            );
            assert!(
                again.is_none_or(|h| !(h.key == key && h.kind == piece.kind)),
                "a taken piece is not offered again"
            );
        }
    }
}
