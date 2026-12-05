//! The railway in the app (`land-transport` design 15 to 24): track laid
//! cell by cell from the pack, cars set down on it, boarded, driven on
//! steam, fed from the coal cart and filled, coupled and uncoupled, two
//! tracks joined, and kept as records on the durable path. Its smoke, lamp
//! and sound are `fx`; what a joined player is sent and shown is `net`
//! (design 26 to 34).
//!
//! The rules are `pbd_core::rail`'s: what may be laid (`Track::extended`),
//! where the rail runs (`Line`), how a train steps, couples and uncouples
//! (`Train`), and the fire and water (`pbd_core::steam::Tender`). This file
//! reads the player's buttons, asks those rules, writes what they answer
//! and draws it. The track's bed, sleepers and rails span the cells and are
//! generated (`rail::span`); the cars, their wheels and the buffer stops
//! are baked (`tools/art/rail_models.py`).
//!
//! Positions: a track's line and a car's pose are body-local `f64` in the
//! planet's frame; the walker's physics `Position` and the render frame
//! are converted at the boundary in `f64`. A train's place is a distance
//! along its track, never a local position that is integrated.

use crate::field_light::{LitByField, LitLikeTerrain};
use crate::hotbar::Hotbar;
use crate::interact::{Act, Interact, Offer, Reader};
use crate::missions::Did;
use crate::planet::{PlanetContact, PlanetRenderFrame};
use crate::saves::WorldSave;
use crate::vehicles::{Fleet, ground_under};
use crate::walking::{HALF_HEIGHT, Pace, Walker, WalkingCamera, WalkingState};
use avian3d::prelude::{LinearVelocity, Position};
use bevy::asset::RenderAssetUsages;
use bevy::math::DMat3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use pbd_core::goods::Good;
use pbd_core::inventory::Item;
use pbd_core::locale::{Localized, tr, tr_with};
use pbd_core::missions::{Happened, Kind as MissionKind};
use pbd_core::rail::RailSettings;
use pbd_core::rail::span::{self, Buf};
use pbd_core::rail::track::{self, Line, TRACK_KIND, TRACK_SCHEMA, Track};
use pbd_core::rail::train::{self, Car, CarKind, Met, TRAIN_KIND, TRAIN_SCHEMA, Train};
use pbd_core::records::Author;
use pbd_core::roads;
use pbd_core::steam::SteamSettings;
use pbd_core::{DQuat, DVec3};
use std::collections::BTreeMap;

const RAIL_PROPS: &[u8] = include_bytes!("../../../assets/models/props/rail_props.glb");
const RAIL_PROPS_RON: &str = include_str!("../../../assets/models/props/rail_props.ron");

/// How far along the look track is laid or a car set down, m.
const REACH_M: f64 = 6.0;
/// How far over a point its ground is asked from, m: over a layer.
const PROBE_UP_M: f64 = 1.3;
/// How near the rail a look's ground must be for a car to be set on it, m.
const SET_ON_M: f64 = 2.5;
/// How near a car's side the player stands to use it, m.
const USE_M: f64 = 3.0;
/// How near a coupling, along the train, F uncouples it, m.
const COUPLING_M: f64 = 0.6;
/// How long the dig button is held to take an end of track or an end car
/// up, s (the carts' own).
const TAKE_UP_S: f32 = 1.0;
const TAKE_UP_REACH_M: f64 = 4.5;
/// A train that has run and then stood this long is written, s.
const REST_S: f32 = 0.5;
/// How often the ground beside a track is looked at again for platforms, s.
const PLATFORMS_S: f32 = 2.0;
/// How far from the walker a track's platforms are looked for, m.
const PLATFORMS_NEAR_M: f64 = 160.0;
/// Where a rider stands in a car, from its middle on the rail: forward and
/// up to the floor, m (the models' footplate and floors).
const ENGINE_STAND: (f64, f64) = (-1.55, 0.92);
const COACH_STAND: (f64, f64) = (0.0, 0.72);
const WAGON_STAND: (f64, f64) = (0.0, 0.8);
/// The wheelsets under each car, from its middle, m (`rail_models.py`).
const ENGINE_AXLES: [f32; 3] = [-1.1, 0.0, 1.1];
const COACH_AXLES: [f32; 4] = [-1.95, -1.05, 1.05, 1.95];
const WAGON_AXLES: [f32; 2] = [-1.15, 1.15];
/// What a train with the player aboard counts under `Travel` and `haul`.
pub const TRAIN: &str = "train";

/// A laid track in the world.
pub struct Laid {
    pub track: Track,
    pub line: Line,
    /// The platform cells its span was last drawn with.
    platforms: BTreeMap<u32, f32>,
    entity: Option<Entity>,
    /// Its span is to be built again.
    stale: bool,
}

impl Laid {
    fn new(track: Track, sea_m: f64) -> Self {
        let line = Line::of(&track, RailSettings::shipped(), sea_m);
        Self {
            track,
            line,
            platforms: BTreeMap::new(),
            entity: None,
            stale: true,
        }
    }
}

/// A train in the world.
pub struct Running {
    pub train: Train,
    /// Seconds stood since it last ran; `None` once written at rest.
    still_s: Option<f32>,
    /// Metres run with the player aboard, and with a loaded wagon too, not
    /// yet told to the missions.
    ridden_m: f64,
    hauled_m: f64,
}

impl Running {
    fn new(train: Train) -> Self {
        Self {
            train,
            still_s: None,
            ridden_m: 0.0,
            hauled_m: 0.0,
        }
    }
}

/// Where the player rides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Riding {
    /// The car's id: it holds through a coupling or an uncoupling.
    pub car: u64,
    /// The side the player came from, to step down on: 1 the car's right.
    side: f64,
}

/// What the dig button is taking up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taking {
    /// The end cell of a track.
    Cell(u64, bool),
    /// An end car of a train.
    Car(u64),
}

/// This world's railway. Who rides is not saved: a player who quits aboard
/// is on foot beside the car on reload, and the train is where it was.
#[derive(Resource, Default)]
pub struct Rails {
    /// This world's tracks and trains are in it.
    pub loaded: Option<u64>,
    pub tracks: BTreeMap<u64, Laid>,
    pub trains: BTreeMap<u64, Running>,
    pub riding: Option<Riding>,
    taking_up: Option<(Taking, f32)>,
    /// Each car's drawn root, by the car's id.
    cars: BTreeMap<u64, Entity>,
    looks: Option<Looks>,
    platforms_in_s: f32,
    /// Seconds until "No steam" may be said again.
    quiet_s: f32,
    /// Seconds until the held dig button shovels again.
    shovel_in_s: f32,
}

/// The dig button is the railway's this frame: the look is on a car, or
/// track is in hand and the look is on a track, so the ground under it is
/// not dug.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailClaim(pub bool);

/// A car drawn: what the pack reads to open a wagon's hold.
#[derive(Component, Debug, Clone, Copy)]
pub struct CarThing {
    pub id: u64,
    pub kind: CarKind,
    /// Its hold's slots; 0 for a car with none.
    pub hold: usize,
    /// Its middle on the rail, body-local.
    pub at: DVec3,
}

/// A wheelset under a car: turned by the distance run.
#[derive(Component)]
struct WheelSet {
    radius: f32,
}

/// A track's drawn span.
#[derive(Component)]
struct TrackThing {
    anchor: DVec3,
}

/// A baked mesh and the material it is drawn with.
type Drawn = (Handle<Mesh>, Handle<StandardMaterial>);

/// The baked models and the textured materials (design 21).
#[derive(Clone)]
struct Looks {
    /// Each model's meshes with their materials, by its part name.
    parts: BTreeMap<String, Vec<Drawn>>,
    bed: Handle<StandardMaterial>,
    sleeper: Handle<StandardMaterial>,
    rail: Handle<StandardMaterial>,
}

#[derive(serde::Deserialize)]
struct PropRow {
    model: String,
    part: String,
    texture: String,
    #[serde(default)]
    #[allow(dead_code)]
    glow: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    height_m: f32,
}

mod capture;
pub mod fx;
pub mod net;
pub mod yard;
pub use capture::CaptureRow;

pub struct RailPlugin;

impl Plugin for RailPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rails>()
            .init_resource::<RailClaim>()
            .init_resource::<yard::YardOrder>()
            .init_resource::<fx::RailFx>()
            .init_resource::<fx::RailLamps>()
            .init_resource::<net::RailNet>()
            .add_systems(
                Update,
                (
                    load,
                    claim,
                    use_rail,
                    lay_and_take_up,
                    footplate,
                    yard::lay_spurs,
                    yard::build_ordered,
                    net::publish,
                    fx::run,
                )
                    .chain()
                    .after(crate::vehicles::place::spawn_fleet)
                    .run_if(crate::world_open),
            )
            .add_systems(
                Update,
                capture::lay_row
                    .after(load)
                    .run_if(resource_exists::<CaptureRow>)
                    .run_if(crate::world_open),
            )
            .add_systems(FixedUpdate, run)
            .add_systems(
                PostUpdate,
                draw.after(crate::planet::update_planet_frame)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .run_if(crate::world_open),
            )
            .add_systems(
                PostUpdate,
                offer
                    .in_set(crate::interact::InteractSet::Offer)
                    .run_if(resource_exists::<Interact>),
            );
    }
}

// ---- What the world is asked ------------------------------------------------

fn settings() -> &'static RailSettings {
    RailSettings::shipped()
}

/// Whether this game is joined to another's world: the host owns the
/// railway there, and this game is shown it (design 33).
fn joined_game(world: &World) -> bool {
    world
        .get_resource::<WorldSave>()
        .is_some_and(WorldSave::joined)
}

/// Refused on a joined game: only the host changes the railway.
fn host_only(world: &World) -> Result<(), Localized> {
    if joined_game(world) {
        Err(tr("rail.host_only"))
    } else {
        Ok(())
    }
}

/// The sea's radius, m: what a track's heights are over.
fn sea_m(world: &World) -> f64 {
    world.get_resource::<crate::sea::Sea>().map_or_else(
        || f64::from(crate::planet::terrain::planet_radius()),
        |s| f64::from(s.radius),
    )
}

/// The world's second, which a tender's fire burns by.
fn now_s(world: &World) -> f64 {
    world
        .get_resource::<crate::sky::Sun>()
        .map_or(0.0, |s| s.clock.seconds)
}

/// The ground's radius under a body-local point, asked from a little over a
/// layer above it.
fn ground_at(world: &World, point: DVec3) -> f64 {
    let up = point.normalize_or(DVec3::Y);
    ground_under(
        world.get_resource::<PlanetContact>(),
        point + up * PROBE_UP_M,
    )
}

#[cfg(test)]
thread_local! {
    /// Cells a test says a plant stands on.
    pub(crate) static TEST_PLANTS: std::cell::RefCell<std::collections::BTreeSet<u32>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// Whether a plant stands up out of `cell`'s ground: a tree the axe has
/// not felled, or a cactus (`pbd_core::flora::stands_plant_in`, what the
/// foliage pass draws there).
fn plant_on(world: &World, cell: u32) -> bool {
    #[cfg(test)]
    if TEST_PLANTS.with(|p| p.borrow().contains(&cell)) {
        return true;
    }
    use pbd_core::gather::{GatherSettings, TREE_KIND, TreeTaken};
    let Some(fine) = world.get_resource::<crate::planet::PlanetFine>() else {
        return false;
    };
    let Some(record) = fine.set.finest_index_of(cell) else {
        return false;
    };
    let r = &fine.set.finest_records()[record];
    let axe_logs = world
        .get_resource::<crate::config::GatherConfig>()
        .map_or_else(|| GatherSettings::default().axe_logs, |g| g.0.axe_logs);
    let taken = world
        .get_resource::<WorldSave>()
        .and_then(|save| save.records.get(TREE_KIND, u64::from(cell)))
        .and_then(|r| r.read::<TreeTaken>())
        .map_or(0, |t| t.logs);
    let config = crate::planet::terrain_config();
    pbd_core::flora::stands_plant_in(
        config.flora.roster(),
        &config.trees,
        r.spare[0],
        r.metadata[1],
        taken >= axe_logs,
    )
}

/// A cell's ground over the sea, m, looked for near radius `near_m`.
fn cell_top(world: &World, cell: u32, near_m: f64) -> Option<f32> {
    let centre = roads::centre(cell)?.as_dvec3();
    Some((ground_at(world, centre * near_m) - sea_m(world)) as f32)
}

/// The walker's feet, body-local in `f64`, and its entity.
fn walker_feet(world: &mut World) -> Option<(Entity, DVec3)> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.physics_center();
    world
        .query_filtered::<(Entity, &Position), With<Walker>>()
        .iter(world)
        .next()
        .map(|(e, p)| {
            let body = p.0.as_dvec3() - centre;
            let up = body.normalize_or(DVec3::Y);
            (e, body - up * f64::from(HALF_HEIGHT))
        })
}

/// The eye and the look, body-local, of the walking camera.
fn eye(world: &mut World) -> Option<(DVec3, DVec3)> {
    let centre = world.get_resource::<PlanetRenderFrame>()?.center;
    world
        .query_filtered::<&GlobalTransform, With<WalkingCamera>>()
        .iter(world)
        .next()
        .map(|t| {
            (
                t.translation().as_dvec3() - centre,
                t.forward().as_vec3().as_dvec3(),
            )
        })
}

/// The ground a look meets within reach, body-local, and whether it is
/// under water.
fn ground_along(world: &World, eye: DVec3, look: DVec3) -> Option<(DVec3, bool)> {
    let contact = world.get_resource::<PlanetContact>();
    let sea = sea_m(world);
    let steps = (REACH_M / 0.2) as usize;
    for k in 1..=steps {
        let p = eye + look * (k as f64 * 0.2);
        let floor = ground_at(world, p);
        if p.length() <= floor {
            let up = p.normalize_or(DVec3::Y);
            let wet = floor < sea + 0.05
                || contact
                    .is_some_and(|c| crate::vehicles::fresh_water(c, up * (floor + 0.3)).is_some());
            return Some((up * floor, wet));
        }
    }
    None
}

fn say(world: &mut World, text: &Localized) {
    if let Some(mut status) = world.get_resource_mut::<crate::fish::FishingStatus>() {
        status.say(&**text, 2.5);
    }
    info!("rail: {text}");
}

/// The good in the selected slot.
fn held_good(world: &World) -> Option<Good> {
    match world.get_resource::<Hotbar>()?.0.held()?.item {
        Item::Good(good) => Some(good),
        _ => None,
    }
}

/// A fresh id from the fleet's counter, which the cars' holds share.
fn fresh_id(world: &mut World) -> u64 {
    let mut fleet = world.resource_mut::<Fleet>();
    let id = fleet.next_id;
    fleet.next_id += 1;
    fleet.dirty = true;
    id
}

/// The other trains on a train's track, by id and stretch.
fn others_on(rails: &Rails, id: u64) -> Vec<(u64, f64, f64)> {
    let s = settings();
    let Some(me) = rails.trains.get(&id) else {
        return Vec::new();
    };
    let Some(laid) = rails.tracks.get(&me.train.track) else {
        return Vec::new();
    };
    rails
        .trains
        .values()
        .filter(|r| r.train.id != id && r.train.track == me.train.track)
        .map(|r| {
            let (lo, hi) = r.train.stretch(&laid.line, s);
            (r.train.id, lo, hi)
        })
        .collect()
}

/// The train a car is in, and its place in it.
fn train_of(rails: &Rails, car: u64) -> Option<(u64, usize)> {
    rails.trains.values().find_map(|r| {
        r.train
            .cars
            .iter()
            .position(|c| c.id == car)
            .map(|i| (r.train.id, i))
    })
}

/// Whether a wagon of this train has something in its hold.
fn loaded(world: &World, t: &Train) -> bool {
    let Some(save) = world.get_resource::<WorldSave>() else {
        return false;
    };
    t.cars.iter().any(|c| {
        let hold = c.kind.spec(settings()).hold;
        hold > 0 && !crate::vehicles::hold::read_sized(save, c.id, hold).is_empty()
    })
}

// ---- Loading ------------------------------------------------------------------

/// This world's railway, once its fleet is in: every track and train the
/// save holds, and the fleet's counter raised over every train and car id.
pub fn load(world: &mut World) {
    let waiting = world.get_resource::<Fleet>().is_some_and(|f| !f.spawned);
    let serial = world.get_resource::<WorldSave>().map(|s| s.serial());
    let loaded = world.resource::<Rails>().loaded;
    if waiting || serial.is_none() || loaded == serial {
        return;
    }
    // A world opened again, or another: what stood is cleared first.
    let old: Vec<Entity> = {
        let rails = world.resource::<Rails>();
        rails
            .tracks
            .values()
            .filter_map(|l| l.entity)
            .chain(rails.cars.values().copied())
            .collect()
    };
    for e in old {
        if let Ok(e) = world.get_entity_mut(e) {
            e.despawn();
        }
    }
    let sea = sea_m(world);
    let (tracks, trains, highest) = {
        let save = world.resource::<WorldSave>();
        (
            track::tracks(&save.records),
            train::trains(&save.records),
            train::highest_id(&save.records),
        )
    };
    if let (Some(highest), Some(mut fleet)) = (highest, world.get_resource_mut::<Fleet>())
        && fleet.next_id <= highest
    {
        fleet.next_id = highest + 1;
        fleet.dirty = true;
    }
    let looks = world.resource::<Rails>().looks.clone();
    let (n_tracks, n_trains) = (tracks.len(), trains.len());
    *world.resource_mut::<Rails>() = Rails {
        loaded: serial,
        tracks: tracks
            .into_iter()
            .map(|t| (t.id, Laid::new(t, sea)))
            .collect(),
        trains: trains
            .into_iter()
            .map(|t| (t.id, Running::new(t)))
            .collect(),
        looks,
        ..Rails::default()
    };
    if n_tracks + n_trains > 0 {
        info!("rail: {n_tracks} tracks and {n_trains} trains back where they were left");
    }
}

/// Write a train's record as the player's. `false` if the save refused it.
fn write(world: &mut World, id: u64) -> bool {
    let Some(record) = world
        .resource::<Rails>()
        .trains
        .get(&id)
        .map(|r| r.train.record())
    else {
        return false;
    };
    if joined_game(world) {
        return true;
    }
    let Some(mut save) = world.get_resource_mut::<WorldSave>() else {
        return true;
    };
    save.note_record_kinds(&[(TRAIN_KIND, TRAIN_SCHEMA)]);
    save.store(&Author::Player(0), vec![record]).is_some()
}

// ---- Laying track and taking it up ----------------------------------------------

/// The track whose cell this is.
fn track_at(rails: &Rails, cell: u32) -> Option<u64> {
    rails
        .tracks
        .values()
        .find(|l| l.track.cells.contains(&cell))
        .map(|l| l.track.id)
}

/// Lay a cell of track where the look meets dry ground: on from the end of
/// the track it is beside, else the first cell of a new track. The good and
/// the record are written in one line; a refusal keeps the good. Where the
/// new end meets another track's end the two are joined (design 28), and
/// an end cell already beside another track's end joins it for no good.
/// The track's id, and whether two were joined.
pub fn lay(world: &mut World, on: DVec3) -> Result<(u64, bool), Localized> {
    host_only(world)?;
    let s = settings();
    let cell = roads::nearest_key(on.normalize_or(DVec3::Y).as_vec3())
        .ok_or_else(|| track::Refused::NotBeside.text())?;
    let top = cell_top(world, cell, on.length()).ok_or_else(|| track::Refused::NotBeside.text())?;
    let own = track_at(world.resource::<Rails>(), cell);
    // The end it carries on from: a track's own other end closes its loop.
    let from = {
        let rails = world.resource::<Rails>();
        rails
            .tracks
            .values()
            .filter(|l| own.is_none_or(|id| id == l.track.id))
            .find_map(|l| l.track.end_beside(cell).map(|end| (l.track.clone(), end)))
    };
    let (next, takes_good) = match (from, own) {
        (Some((old, at_end)), _) => {
            let next = old
                .extended(s, cell, top, at_end)
                .map_err(track::Refused::text)?;
            let grew = next.len() > old.len();
            (next, grew)
        }
        (None, Some(id)) => {
            return match join_ends(world, id)? {
                Some(kept) => Ok((kept, true)),
                None => Err(track::Refused::Taken.text()),
            };
        }
        (None, None) => {
            let id = world
                .get_resource::<WorldSave>()
                .map_or(1, |save| track::next_track_id(&save.records))
                .max(
                    world
                        .resource::<Rails>()
                        .tracks
                        .keys()
                        .next_back()
                        .map_or(1, |k| k + 1),
                );
            (
                Track::start(id, cell, top).map_err(track::Refused::text)?,
                true,
            )
        }
    };
    if takes_good {
        // No track through a tree or a cactus (design 37), as a building
        // site is never set out round one.
        if plant_on(world, cell) {
            return Err(tr("rail.refused.plant"));
        }
        // The bed's banks stand on the ground beside the cell too: no
        // higher over a drop there than over its own (design 36).
        if let Some(k) = next.cells.iter().position(|c| *c == cell) {
            let near = sea_m(world) + next.rail_heights(s)[k];
            let top_of = |beside: u32| cell_top(world, beside, near);
            if next.bank_at(s, k, &top_of) > f64::from(s.max_bank_m) + 1e-6 {
                return Err(track::Refused::BankTooHigh.text());
            }
        }
    }
    let mut slots = world.resource::<Hotbar>().0.clone();
    if takes_good && !slots.take_item(Item::Good(Good::RAIL_TRACK), 1) {
        return Err(tr("rail.no_track"));
    }
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| save.store_with_hands(next.record(), TRACK_SCHEMA, &slots));
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    world.resource_mut::<Hotbar>().0 = slots;
    let id = next.id;
    let sea = sea_m(world);
    let mut rails = world.resource_mut::<Rails>();
    let entity = rails.tracks.get(&id).and_then(|l| l.entity);
    let mut laid = Laid::new(next, sea);
    laid.entity = entity;
    rails.tracks.insert(id, laid);
    if takes_good {
        world.write_message(Did::new(MissionKind::Place, Good::RAIL_TRACK.code(), 1));
    }
    // A join refused leaves the cell laid and the two tracks apart.
    match join_ends(world, id) {
        Ok(Some(kept)) => Ok((kept, true)),
        Ok(None) => Ok((id, false)),
        Err(why) => {
            info!("rail: track {id} not joined: {why:?}");
            Ok((id, false))
        }
    }
}

/// How far a cell reaches along a track, m, to clear a join of cars.
const JOIN_CELL_M: f64 = 2.9;

/// Join track `id` to another whose end is across a side of one of its
/// ends (design 28). The longer keeps its id (the lower id on a tie); the
/// joined track is written first, then the other marked gone, then the
/// trains that stood on the other, on their same rail. `None` where no
/// other track's end meets it; refused as a lay is, or while a car stands
/// near the join.
fn join_ends(world: &mut World, id: u64) -> Result<Option<u64>, Localized> {
    host_only(world)?;
    let s = settings();
    let found = {
        let rails = world.resource::<Rails>();
        let Some(me) = rails.tracks.get(&id) else {
            return Ok(None);
        };
        rails
            .tracks
            .values()
            .filter(|l| l.track.id != id)
            .find(|l| !me.track.meets(&l.track).is_empty())
            .map(|l| (me.track.clone(), l.track.clone()))
    };
    let Some((a, b)) = found else {
        return Ok(None);
    };
    let (kept, dropped) = if (b.len(), std::cmp::Reverse(b.id)) > (a.len(), std::cmp::Reverse(a.id))
    {
        (b, a)
    } else {
        (a, b)
    };
    let one = kept.joined(&dropped, s).map_err(track::Refused::text)?;
    // Which end of each met: the kept track's places did not move.
    let kept_last = one.base == kept.base;
    let kept_end = if kept_last {
        kept.cells[kept.len() - 1]
    } else {
        kept.cells[0]
    };
    let dropped_last = !roads::neighbours(kept_end).contains(&dropped.cells[0]);
    let clear = f64::from(s.max_fillet + 1) * JOIN_CELL_M;
    let rehomed = {
        let rails = world.resource::<Rails>();
        let mut moved = Vec::new();
        for (track, last) in [(&kept, kept_last), (&dropped, dropped_last)] {
            let Some(laid) = rails.tracks.get(&track.id) else {
                continue;
            };
            let end_s = if last { laid.line.length() } else { 0.0 };
            for r in rails.trains.values().filter(|r| r.train.track == track.id) {
                let (lo, hi) = r.train.stretch(&laid.line, s);
                if (lo - clear..=hi + clear).contains(&end_s) {
                    return Err(tr("rail.refused.train_there"));
                }
                if track.id == dropped.id {
                    let Some((u, facing)) =
                        track::rehomed(&dropped, &one, r.train.u, r.train.facing)
                    else {
                        return Err(tr("rail.refused.train_there"));
                    };
                    let mut t = r.train.clone();
                    (t.track, t.u, t.facing) = (one.id, u, facing);
                    moved.push(t);
                }
            }
        }
        moved
    };
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| {
            save.note_record_kinds(&[(TRACK_KIND, TRACK_SCHEMA), (TRAIN_KIND, TRAIN_SCHEMA)]);
            let mut records = vec![one.record(), dropped.gone_record()];
            records.extend(rehomed.iter().map(Train::record));
            save.store(&Author::Player(0), records).is_some()
        });
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    let sea = sea_m(world);
    let gone = {
        let mut rails = world.resource_mut::<Rails>();
        let gone = rails.tracks.remove(&dropped.id).and_then(|l| l.entity);
        let entity = rails.tracks.get(&one.id).and_then(|l| l.entity);
        let mut laid = Laid::new(one.clone(), sea);
        laid.entity = entity;
        rails.tracks.insert(one.id, laid);
        for t in rehomed {
            if let Some(r) = rails.trains.get_mut(&t.id) {
                r.train = t;
            }
        }
        gone
    };
    if let Some(e) = gone
        && let Ok(e) = world.get_entity_mut(e)
    {
        e.despawn();
    }
    info!("rail: track {} joined into track {}", dropped.id, one.id);
    Ok(Some(one.id))
}

/// Take up the end cell of a track (its last, or its first): the good back
/// and the record in one line. A loop is opened at its join instead and
/// gives nothing back. Refused while a train stands there, and on a cell
/// of a finished rail yard's own track (design 38).
pub fn take_up_cell(world: &mut World, id: u64, at_end: bool) -> Result<(), Localized> {
    host_only(world)?;
    let s = settings();
    let sea = sea_m(world);
    let Some(old) = world
        .resource::<Rails>()
        .tracks
        .get(&id)
        .map(|l| (l.track.clone(), l.line.clone()))
    else {
        return Ok(());
    };
    let (old, old_line) = old;
    let end = if at_end {
        old.cells.last().copied()
    } else {
        old.cells.first().copied()
    };
    if !old.closed && end.is_some_and(|c| yard::spur_cells_of(world).contains(&c)) {
        return Err(tr("rail.yard.spur"));
    }
    let next = old.shortened(at_end);
    let next_line = next.as_ref().map(|t| Line::of(t, s, sea));
    // No train may be left off the rail.
    let stands = {
        let rails = world.resource::<Rails>();
        rails
            .trains
            .values()
            .filter(|r| r.train.track == id)
            .any(|r| {
                let Some(line) = next_line.as_ref() else {
                    return true;
                };
                let (lo, hi) = r.train.stretch(&old_line, s);
                let buffer = f64::from(s.buffer_m);
                [lo - buffer, hi + buffer].into_iter().any(|d| {
                    let (p, _) = old_line.at(old_line.on(d));
                    line.nearest(p).1 > 0.3
                })
            })
    };
    if stands {
        return Err(tr("rail.refused.train_there"));
    }
    let gives = next.as_ref().is_none_or(|n| n.len() < old.len());
    let mut slots = world.resource::<Hotbar>().0.clone();
    if gives && slots.give(Item::Good(Good::RAIL_TRACK), 1) > 0 {
        return Err(tr("farm.no_room"));
    }
    let record = next
        .as_ref()
        .map_or_else(|| old.gone_record(), Track::record);
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| save.store_with_hands(record, TRACK_SCHEMA, &slots));
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    world.resource_mut::<Hotbar>().0 = slots;
    let gone = {
        let mut rails = world.resource_mut::<Rails>();
        match next {
            Some(t) => {
                let entity = rails.tracks.get(&id).and_then(|l| l.entity);
                let mut laid = Laid::new(t, sea);
                laid.entity = entity;
                rails.tracks.insert(id, laid);
                None
            }
            None => rails.tracks.remove(&id).and_then(|l| l.entity),
        }
    };
    if let Some(e) = gone
        && let Ok(e) = world.get_entity_mut(e)
    {
        e.despawn();
    }
    Ok(())
}

// ---- Cars set down and taken up ------------------------------------------------

/// Set a car of `kind` on the track nearest `on`: coupled to a train whose
/// end is in reach, else a train of its own, its front the way `look`
/// points. The good and the record are written in one line.
pub fn set_down(
    world: &mut World,
    kind: CarKind,
    on: DVec3,
    look: DVec3,
) -> Result<u64, Localized> {
    host_only(world)?;
    let good = Good::by_code(kind.code()).ok_or_else(|| tr("rail.no_track_here"))?;
    let found = {
        let rails = world.resource::<Rails>();
        rails
            .tracks
            .values()
            .map(|l| {
                let (at_s, off) = l.line.nearest(on);
                (l.track.id, at_s, off)
            })
            .filter(|(_, _, off)| *off <= SET_ON_M)
            .min_by(|a, b| a.2.total_cmp(&b.2))
    };
    let Some((track_id, at_s, _)) = found else {
        return Err(tr("rail.no_track_here"));
    };
    let mut slots = world.resource::<Hotbar>().0.clone();
    if !slots.take_item(Item::Good(good), 1) {
        return Err(tr("rail.no_track_here"));
    }
    let facing = {
        let rails = world.resource::<Rails>();
        let (_, tangent) = rails.tracks[&track_id].line.at(at_s);
        if look.dot(tangent) < 0.0 { -1.0 } else { 1.0 }
    };
    set_on_track(world, kind, track_id, at_s, facing, slots)
}

/// Set a car of `kind` on track `track_id` at `at_s`, facing `facing`, and
/// write its train with the pack `slots` (already paid) in one stored
/// line; it raises `Place` with the car's code. Setting a car down by hand
/// and a rail yard's Build both end here (design 38).
pub(crate) fn set_on_track(
    world: &mut World,
    kind: CarKind,
    track_id: u64,
    at_s: f64,
    facing: f64,
    slots: pbd_core::inventory::Slots,
) -> Result<u64, Localized> {
    let s = settings();
    let (car_id, train_id) = (fresh_id(world), fresh_id(world));
    let made = {
        let rails = world.resource::<Rails>();
        let Some(laid) = rails.tracks.get(&track_id) else {
            return Err(tr("rail.no_track_here"));
        };
        let on_track: Vec<Train> = rails
            .trains
            .values()
            .filter(|r| r.train.track == track_id)
            .map(|r| r.train.clone())
            .collect();
        train::set_on(
            &on_track,
            &laid.line,
            s,
            track_id,
            Car::new(car_id, kind),
            train_id,
            at_s,
            facing,
        )
        .map_err(train::NoRoom::text)?
    };
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| save.store_with_hands(made.record(), TRAIN_SCHEMA, &slots));
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    world.resource_mut::<Hotbar>().0 = slots;
    let id = made.id;
    world
        .resource_mut::<Rails>()
        .trains
        .insert(id, Running::new(made));
    world.write_message(Did::new(MissionKind::Place, kind.code(), 1));
    Ok(car_id)
}

/// Take the car `car` up off the end of its standing train: the good back
/// and the record in one line. A wagon is emptied first; a car in the
/// middle is uncoupled first.
pub fn take_up_car(world: &mut World, car: u64) -> Result<(), Localized> {
    host_only(world)?;
    let s = settings();
    let Some((train_id, index)) = train_of(world.resource::<Rails>(), car) else {
        return Ok(());
    };
    let (t, line) = {
        let rails = world.resource::<Rails>();
        let t = rails.trains[&train_id].train.clone();
        let Some(laid) = rails.tracks.get(&t.track) else {
            return Ok(());
        };
        (t, laid.line.clone())
    };
    if world.resource::<Rails>().riding.is_some_and(|r| {
        train_of(world.resource::<Rails>(), r.car).is_some_and(|(id, _)| id == train_id)
    }) || t.speed.abs() > 0.02
    {
        return Err(tr("rail.refused.moving"));
    }
    let front = index == 0;
    if !front && index + 1 != t.cars.len() {
        return Err(tr("rail.uncouple_first"));
    }
    let kind = t.cars[index].kind;
    let hold = kind.spec(s).hold;
    if hold > 0
        && world
            .get_resource::<WorldSave>()
            .is_some_and(|save| !crate::vehicles::hold::read_sized(save, car, hold).is_empty())
    {
        return Err(tr("rail.empty_first"));
    }
    let Some(good) = Good::by_code(kind.code()) else {
        return Ok(());
    };
    let mut slots = world.resource::<Hotbar>().0.clone();
    if slots.give(Item::Good(good), 1) > 0 {
        return Err(tr("farm.no_room"));
    }
    let (rest, _) = t.without_end(front, &line, s);
    let record = rest.as_ref().map_or_else(|| t.gone_record(), Train::record);
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| save.store_with_hands(record, TRAIN_SCHEMA, &slots));
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    world.resource_mut::<Hotbar>().0 = slots;
    let mut rails = world.resource_mut::<Rails>();
    match rest {
        Some(rest) => {
            rails.trains.insert(train_id, Running::new(rest));
        }
        None => {
            rails.trains.remove(&train_id);
        }
    }
    Ok(())
}

/// The car the look is on, within reach: its id and how far along the look.
fn aimed_car(rails: &Rails, eye: DVec3, look: DVec3) -> Option<(u64, f64)> {
    let s = settings();
    let mut best: Option<(u64, f64)> = None;
    for r in rails.trains.values() {
        let Some(laid) = rails.tracks.get(&r.train.track) else {
            continue;
        };
        for (i, car) in r.train.cars.iter().enumerate() {
            let pose = r.train.pose(i, &laid.line, s);
            let to = pose.at + pose.up * 1.2 - eye;
            let along = to.dot(look);
            let off = (to - look * along).length();
            if along > 0.0
                && along <= TAKE_UP_REACH_M
                && off <= 1.5
                && best.is_none_or(|b| along < b.1)
            {
                best = Some((car.id, along));
            }
        }
    }
    best
}

/// The end of track the look is on, with track in hand: the track's id and
/// whether it is its last cell.
fn aimed_end(world: &World, eye: DVec3, look: DVec3) -> Option<(u64, bool)> {
    let (on, _) = ground_along(world, eye, look)?;
    let cell = roads::nearest_key(on.normalize_or(DVec3::Y).as_vec3())?;
    let rails = world.resource::<Rails>();
    let laid = rails.tracks.get(&track_at(rails, cell)?)?;
    let cells = &laid.track.cells;
    if cells.last() == Some(&cell) {
        Some((laid.track.id, true))
    } else if cells.first() == Some(&cell) {
        Some((laid.track.id, false))
    } else {
        None
    }
}

/// Whether the dig button is the railway's now.
fn claims(world: &mut World) -> bool {
    let on_foot = world
        .get_resource::<WalkingState>()
        .is_some_and(|w| w.active);
    if !on_foot || world.resource::<Rails>().loaded.is_none() {
        return false;
    }
    // Aboard, the buttons are the footplate's (design 27 and 31).
    if world.resource::<Rails>().riding.is_some() {
        return true;
    }
    let Some((eye, look)) = eye(world) else {
        return false;
    };
    if aimed_car(world.resource::<Rails>(), eye, look).is_some() {
        return true;
    }
    held_good(world) == Some(Good::RAIL_TRACK)
        && ground_along(world, eye, look).is_some_and(|(on, _)| {
            roads::nearest_key(on.normalize_or(DVec3::Y).as_vec3())
                .is_some_and(|cell| track_at(world.resource::<Rails>(), cell).is_some())
        })
}

/// Keep [`RailClaim`] for the frame.
fn claim(world: &mut World) {
    let mine = claims(world);
    world.resource_mut::<RailClaim>().0 = mine;
}

/// The place button with track or a car in hand lays it or sets it down;
/// the dig button held takes up the end of track looked at (with track in
/// hand) or the end car looked at.
fn lay_and_take_up(world: &mut World) {
    let on_foot = world
        .get_resource::<WalkingState>()
        .is_some_and(|w| w.active && (w.captured || w.scripted));
    let menu = world
        .get_resource::<crate::controls::MenuOpen>()
        .is_some_and(|m| m.0);
    let rails = world.resource::<Rails>();
    if !on_foot || menu || rails.riding.is_some() || rails.loaded.is_none() {
        world.resource_mut::<Rails>().taking_up = None;
        return;
    }
    let Some(buttons) = world.get_resource::<ButtonInput<MouseButton>>() else {
        return;
    };
    let place = buttons.just_pressed(MouseButton::Right);
    let dig = buttons.pressed(MouseButton::Left);
    let held = held_good(world);
    let Some((eye, look)) = eye(world) else {
        return;
    };
    if place && let Some(good) = held {
        let car = CarKind::of_code(good.code());
        if good == Good::RAIL_TRACK || car.is_some() {
            let done = match ground_along(world, eye, look) {
                None => Err(tr("rail.no_ground")),
                Some((_, true)) => Err(tr("rail.refused.wet")),
                Some((on, false)) => match car {
                    Some(kind) => set_down(world, kind, on, look)
                        .map(|_| tr_with("rail.set_down", &[("car", &kind.name())])),
                    None => lay(world, on).map(|(_, joined)| {
                        if joined {
                            tr("rail.joined")
                        } else {
                            tr("rail.laid")
                        }
                    }),
                },
            };
            match done {
                Ok(text) | Err(text) => say(world, &text),
            }
        }
    }
    if !dig {
        world.resource_mut::<Rails>().taking_up = None;
        return;
    }
    let target = aimed_car(world.resource::<Rails>(), eye, look)
        .map(|(car, _)| Taking::Car(car))
        .or_else(|| {
            (held == Some(Good::RAIL_TRACK))
                .then(|| aimed_end(world, eye, look))
                .flatten()
                .map(|(id, end)| Taking::Cell(id, end))
        });
    let Some(target) = target else {
        world.resource_mut::<Rails>().taking_up = None;
        return;
    };
    let dt = world.resource::<Time>().delta_secs();
    let held_s = {
        let mut rails = world.resource_mut::<Rails>();
        let held_s = match rails.taking_up {
            Some((t, s)) if t == target => s + dt,
            _ => dt,
        };
        rails.taking_up = Some((target, held_s));
        held_s
    };
    if held_s < TAKE_UP_S {
        return;
    }
    world.resource_mut::<Rails>().taking_up = None;
    let done = match target {
        Taking::Cell(id, end) => take_up_cell(world, id, end).map(|()| tr("rail.taken_up")),
        Taking::Car(car) => {
            let name = train_of(world.resource::<Rails>(), car).map(|(id, i)| {
                world.resource::<Rails>().trains[&id].train.cars[i]
                    .kind
                    .name()
            });
            take_up_car(world, car).map(|()| match name {
                Some(name) => tr_with("rail.car_taken_up", &[("car", &name)]),
                None => tr("rail.taken_up"),
            })
        }
    };
    match done {
        Ok(text) | Err(text) => say(world, &text),
    }
}

// ---- The interact key -----------------------------------------------------------

/// What F is done to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// A car, by its id.
    Car(u64),
    /// The coupling ahead of a train's car `at` (1 to its last).
    Coupling(u64, usize),
}

/// An engine's fire and water, as the prompt's second line.
fn tender_line(car: &Car, now: f64) -> Option<Localized> {
    let (fuel, water) = car.tender?.left(now);
    let minutes = |v: f64| (v / 60.0).ceil() as u32;
    Some(tr_with(
        "rail.tender",
        &[("fire", &minutes(fuel)), ("water", &minutes(water))],
    ))
}

/// What F would do with the railway now, and to what.
pub fn what_f_does(world: &mut World) -> Option<(Act, Target, Localized, Option<Localized>)> {
    let s = settings();
    let now = now_s(world);
    if let Some(r) = world.resource::<Rails>().riding {
        let rails = world.resource::<Rails>();
        let (train_id, i) = train_of(rails, r.car)?;
        let car = rails.trains[&train_id].train.cars[i];
        return Some((
            Act::LeaveTrain,
            Target::Car(r.car),
            car.kind.name(),
            tender_line(&car, now),
        ));
    }
    let (_, feet) = walker_feet(world)?;
    let held = held_good(world);
    // On a joined game the host drives, fills and couples; a car is boarded.
    let joined = joined_game(world);
    let water = held == Some(Good::WATER_BUCKET) && !joined;
    let rails = world.resource::<Rails>();
    let mut best: Option<(f64, Act, Target, Localized, Option<Localized>)> = None;
    for r in rails.trains.values() {
        let t = &r.train;
        let Some(laid) = rails.tracks.get(&t.track) else {
            continue;
        };
        let (at_s, off) = laid.line.nearest(feet);
        if off > USE_M {
            continue;
        }
        let Some((i, _)) = t.car_near(&laid.line, s, at_s) else {
            continue;
        };
        let car = t.cars[i];
        let pose = t.pose(i, &laid.line, s);
        let half = f64::from(car.kind.spec(s).length_m) * 0.5;
        // Along the train from the car's middle, toward the train's front.
        let ahead = if car.flipped {
            -pose.forward
        } else {
            pose.forward
        };
        let along = (feet - pose.at).dot(ahead);
        if along.abs() > half + COUPLING_M {
            continue;
        }
        let coupling = if along > half - COUPLING_M && i > 0 {
            Some(i)
        } else if along < -(half - COUPLING_M) && i + 1 < t.cars.len() {
            Some(i + 1)
        } else {
            None
        };
        let (act, target, thing, detail) = match coupling {
            Some(at) if t.speed.abs() < 0.02 && !joined => (
                Act::Uncouple,
                Target::Coupling(t.id, at),
                t.cars[at].kind.name(),
                None,
            ),
            _ => {
                let act = match car.kind {
                    CarKind::TankEngine if water => Act::FillTender,
                    CarKind::TankEngine if !joined => Act::DriveTrain,
                    _ => Act::BoardTrain,
                };
                (
                    act,
                    Target::Car(car.id),
                    car.kind.name(),
                    tender_line(&car, now),
                )
            }
        };
        if best.as_ref().is_none_or(|b| off < b.0) {
            best = Some((off, act, target, thing, detail));
        }
    }
    best.map(|(_, a, t, thing, detail)| (a, t, thing, detail))
}

fn offer(world: &mut World) {
    let walking = world
        .get_resource::<WalkingState>()
        .is_some_and(|w| w.active);
    if !walking || world.resource::<Rails>().loaded.is_none() {
        return;
    }
    if let Some((act, _, thing, detail)) = what_f_does(world) {
        let offer = Offer::new(act, thing);
        world.resource_mut::<Interact>().offer(match detail {
            Some(detail) => offer.with_detail(detail),
            None => offer,
        });
    }
}

/// F with the railway: board or leave a car, fill an engine, uncouple a
/// train.
fn use_rail(world: &mut World) {
    if world
        .get_resource::<crate::controls::MenuOpen>()
        .is_some_and(|m| m.0)
    {
        return;
    }
    let key = world
        .get_resource::<crate::controls::KeyBinds>()
        .map_or(KeyCode::KeyF, crate::interact::key);
    let pressed = world
        .get_resource::<ButtonInput<KeyCode>>()
        .is_some_and(|k| k.just_pressed(key));
    if !pressed || !crate::interact::may(world.get_resource::<Interact>(), Reader::Rail) {
        return;
    }
    let Some((act, target, _, _)) = what_f_does(world) else {
        return;
    };
    let said = match (act, target) {
        (Act::LeaveTrain, _) => {
            step_down(world);
            None
        }
        (Act::DriveTrain | Act::BoardTrain, Target::Car(car)) => {
            board(world, car);
            None
        }
        (Act::FillTender, Target::Car(car)) => Some(fill(world, car)),
        (Act::Uncouple, Target::Coupling(id, at)) => Some(uncouple(world, id, at)),
        _ => None,
    };
    if let Some(Ok(text) | Err(text)) = said {
        say(world, &text);
    }
}

/// Where a rider stands in a car: forward of its middle and up to its
/// floor, m.
fn stand_in(kind: CarKind) -> (f64, f64) {
    match kind {
        CarKind::TankEngine => ENGINE_STAND,
        CarKind::Coach => COACH_STAND,
        CarKind::Wagon => WAGON_STAND,
    }
}

/// The side of a car the walker stands on: 1 its right.
fn side_of(world: &mut World, car: u64) -> Option<f64> {
    let s = settings();
    let (_, feet) = walker_feet(world)?;
    let rails = world.resource::<Rails>();
    let (id, i) = train_of(rails, car)?;
    let t = &rails.trains[&id].train;
    let pose = t.pose(i, &rails.tracks.get(&t.track)?.line, s);
    let right = pose.forward.cross(pose.up);
    Some(if (feet - pose.at).dot(right) < 0.0 {
        -1.0
    } else {
        1.0
    })
}

/// Step into a car: the walker is carried in it, its own camera and look
/// kept; on an engine's footplate the move keys work the regulator.
pub fn board(world: &mut World, car: u64) {
    let side = side_of(world, car).unwrap_or(1.0);
    world.resource_mut::<Rails>().riding = Some(Riding { car, side });
    if let Some(mut pace) = world.get_resource_mut::<Pace>() {
        pace.cap_mps = Some(0.0);
    }
    info!("rail: aboard car {car}");
}

/// Step down beside the car, on the side come from: the train stays where
/// it is and is written.
pub fn step_down(world: &mut World) {
    let s = settings();
    let Some(riding) = world.resource_mut::<Rails>().riding.take() else {
        return;
    };
    world.insert_resource(Carried(None));
    if let Some(mut pace) = world.get_resource_mut::<Pace>() {
        pace.cap_mps = None;
    }
    let Some((train_id, i)) = train_of(world.resource::<Rails>(), riding.car) else {
        return;
    };
    let joined = joined_game(world);
    let pose = {
        let mut rails = world.resource_mut::<Rails>();
        let Some(r) = rails.trains.get_mut(&train_id) else {
            return;
        };
        // The host's train is not this game's to stop.
        if !joined {
            r.train.speed = 0.0;
            r.still_s = None;
        }
        let t = r.train.clone();
        let Some(laid) = rails.tracks.get(&t.track) else {
            return;
        };
        t.pose(i, &laid.line, s)
    };
    // Beside the car, on the ground or the platform there.
    let right = pose.forward.cross(pose.up);
    let side = pose.at + right * (riding.side * 2.1) + pose.up * 1.0;
    let ground = ground_at(world, side);
    let stood = side.normalize_or(DVec3::Y) * (ground + f64::from(HALF_HEIGHT) + 0.05);
    if let Some(centre) = world
        .get_resource::<PlanetRenderFrame>()
        .map(|f| f.physics_center())
        && let Some((walker, _)) = walker_feet(world)
        && let Some(mut p) = world.get_mut::<Position>(walker)
    {
        p.0 = (centre + stood).as_vec3();
    }
    if !write(world, train_id) {
        say(world, &tr("rail.unsaved"));
    }
    info!("rail: stepped down");
}

/// The engine `car` with its tender changed by `change`, written with the
/// slots `change` left in one line.
fn with_tender(
    world: &mut World,
    car: u64,
    change: impl FnOnce(
        &mut pbd_core::steam::Tender,
        &mut pbd_core::inventory::Slots,
    ) -> Result<Localized, Localized>,
) -> Result<Localized, Localized> {
    let (train_id, i) =
        train_of(world.resource::<Rails>(), car).ok_or_else(|| tr("rail.unsaved"))?;
    let mut t = world.resource::<Rails>().trains[&train_id].train.clone();
    let mut tender = t.cars[i].tender.unwrap_or_default();
    let mut slots = world.resource::<Hotbar>().0.clone();
    let said = change(&mut tender, &mut slots)?;
    t.cars[i].tender = Some(tender);
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| save.store_with_hands(t.record(), TRAIN_SCHEMA, &slots));
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    world.resource_mut::<Hotbar>().0 = slots;
    if let Some(r) = world.resource_mut::<Rails>().trains.get_mut(&train_id) {
        r.train.cars[i].tender = Some(tender);
    }
    Ok(said)
}

/// One shovel stroke on the footplate of engine `car` (design 27): a piece
/// of fuel from the coal cart, the freight car coupled next to it, into
/// its firebox. The cart's hold and the train are written together, the
/// hold first.
pub fn shovel(world: &mut World, car: u64) -> Result<(), Localized> {
    use crate::vehicles::hold;
    use pbd_core::vehicle::hold::{HOLD_KIND, HOLD_SCHEMA, Hold};
    host_only(world)?;
    let s = settings();
    let now = now_s(world);
    let (train_id, i) =
        train_of(world.resource::<Rails>(), car).ok_or_else(|| tr("rail.unsaved"))?;
    let mut t = world.resource::<Rails>().trains[&train_id].train.clone();
    let mut tender = t.cars[i].tender.unwrap_or_default();
    let carts: Vec<u64> = t.coal_carts(i).into_iter().map(|k| t.cars[k].id).collect();
    let size = CarKind::Wagon.spec(s).hold;
    let mut holds: Vec<Hold> = carts
        .iter()
        .map(|id| match world.get_resource::<WorldSave>() {
            Some(save) => hold::read_sized(save, *id, size),
            None => Hold::sized(size),
        })
        .collect();
    let (k, _) = train::shovel(&mut tender, &mut holds, SteamSettings::shipped(), now)
        .map_err(train::NoStroke::text)?;
    t.cars[i].tender = Some(tender);
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| {
            save.note_record_kinds(&[(HOLD_KIND, HOLD_SCHEMA), (TRAIN_KIND, TRAIN_SCHEMA)]);
            save.store(
                &Author::Player(0),
                vec![hold::record(carts[k], &holds[k]), t.record()],
            )
            .is_some()
        });
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    if let Some(r) = world.resource_mut::<Rails>().trains.get_mut(&train_id) {
        r.train.cars[i].tender = Some(tender);
    }
    world.write_message(Did::new(MissionKind::Drive, "tank-engine", 1));
    Ok(())
}

/// On an engine's footplate (design 27 and 31): the dig button shovels
/// from the coal cart, again and again while it is held, and the place
/// button blows the whistle.
fn footplate(world: &mut World) {
    let dt = world.get_resource::<Time>().map_or(0.0, |t| t.delta_secs());
    let free = world
        .get_resource::<WalkingState>()
        .is_some_and(|w| w.active && (w.captured || w.scripted))
        && !world
            .get_resource::<crate::controls::MenuOpen>()
            .is_some_and(|m| m.0);
    let engine = world.resource::<Rails>().riding.and_then(|r| {
        let rails = world.resource::<Rails>();
        let (id, i) = train_of(rails, r.car)?;
        let t = &rails.trains[&id].train;
        (t.cars[i].kind == CarKind::TankEngine).then_some((r.car, t.cars[i]))
    });
    let buttons = world.get_resource::<ButtonInput<MouseButton>>().map(|b| {
        (
            b.pressed(MouseButton::Left),
            b.just_pressed(MouseButton::Left),
            b.just_pressed(MouseButton::Right),
        )
    });
    let (Some((car, engine)), Some((dig, dig_now, place)), true) = (engine, buttons, free) else {
        world.resource_mut::<Rails>().shovel_in_s = 0.0;
        return;
    };
    if place {
        let now = now_s(world);
        if engine.tender.is_some_and(|t| t.steaming(now)) {
            world.resource_mut::<fx::RailFx>().whistles.push(car);
        } else {
            say(world, &tr("rail.whistle_no_steam"));
        }
    }
    let due = {
        let mut rails = world.resource_mut::<Rails>();
        rails.shovel_in_s = (rails.shovel_in_s - dt).max(0.0);
        let due = dig && (dig_now || rails.shovel_in_s == 0.0);
        if due {
            rails.shovel_in_s = settings().shovel_every_s;
        }
        due
    };
    if due {
        match shovel(world, car) {
            Ok(()) => world.resource_mut::<fx::RailFx>().shovels.push(car),
            Err(why) => say(world, &why),
        }
    }
}

/// Pour the water bucket in hand into an engine's tank: the empty bucket
/// comes back.
pub fn fill(world: &mut World, car: u64) -> Result<Localized, Localized> {
    host_only(world)?;
    let now = now_s(world);
    with_tender(world, car, |tender, slots| {
        if !tender.fill(SteamSettings::shipped(), 1, now) {
            return Err(tr("rail.tank_full"));
        }
        if !slots.take_item(Item::Good(Good::WATER_BUCKET), 1) {
            return Err(tr("rail.no_water"));
        }
        if slots.give(Item::Good(Good::BUCKET), 1) > 0 {
            return Err(tr("farm.no_room"));
        }
        Ok(tr("rail.filled"))
    })
}

/// Uncouple a standing train ahead of its car `at`: the rear is a train of
/// its own, written first, so a crash between the two lines leaves no car
/// in neither (`train::trains` keeps a car named twice with the longer).
pub fn uncouple(world: &mut World, id: u64, at: usize) -> Result<Localized, Localized> {
    host_only(world)?;
    let s = settings();
    let parts = {
        let rails = world.resource::<Rails>();
        let Some(r) = rails.trains.get(&id) else {
            return Err(tr("rail.unsaved"));
        };
        let Some(laid) = rails.tracks.get(&r.train.track) else {
            return Err(tr("rail.unsaved"));
        };
        (r.train.clone(), laid.line.clone())
    };
    let (t, line) = parts;
    let new_id = fresh_id(world);
    let Some((front, rear)) = t.uncoupled(at, new_id, &line, s) else {
        return Err(tr("rail.unsaved"));
    };
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| {
            save.note_record_kinds(&[(TRAIN_KIND, TRAIN_SCHEMA)]);
            save.store(&Author::Player(0), vec![rear.record(), front.record()])
                .is_some()
        });
    if !stored {
        return Err(tr("rail.unsaved"));
    }
    let mut rails = world.resource_mut::<Rails>();
    rails.trains.insert(front.id, Running::new(front));
    rails.trains.insert(rear.id, Running::new(rear));
    Ok(tr("rail.uncoupled"))
}

/// Couple train `id` to the train `other` it met: one train of both, kept
/// under `id`. The merged record is written before the other's is marked
/// gone.
pub fn couple(world: &mut World, id: u64, other: u64) -> bool {
    if joined_game(world) {
        return false;
    }
    let s = settings();
    let merged = {
        let rails = world.resource::<Rails>();
        let (Some(a), Some(b)) = (rails.trains.get(&id), rails.trains.get(&other)) else {
            return false;
        };
        let Some(laid) = rails.tracks.get(&a.train.track) else {
            return false;
        };
        (a.train.coupled(&b.train, &laid.line, s), b.train.clone())
    };
    let (merged, gone) = merged;
    let stored = world
        .get_resource_mut::<WorldSave>()
        .is_none_or(|mut save| {
            save.note_record_kinds(&[(TRAIN_KIND, TRAIN_SCHEMA)]);
            save.store(
                &Author::Player(0),
                vec![merged.record(), gone.gone_record()],
            )
            .is_some()
        });
    if !stored {
        return false;
    }
    let mut rails = world.resource_mut::<Rails>();
    rails.trains.remove(&other);
    if let Some(r) = rails.trains.get_mut(&id) {
        r.train = merged;
        r.still_s = None;
    }
    true
}

// ---- Running --------------------------------------------------------------------

/// Each fixed tick: the train the player drives is stepped by the move
/// keys and its steam, any train still rolling is stepped to a stand, a
/// train that meets another couples to it, the rider is carried, and a
/// train that has come to rest is written.
pub fn run(world: &mut World) {
    let dt = world
        .get_resource::<Time>()
        .map_or(0.0, |t| t.delta_secs_f64());
    step_all(world, dt);
}

/// [`run`], for `dt` seconds.
pub fn step_all(world: &mut World, dt: f64) {
    if dt <= 0.0 || world.resource::<Rails>().loaded.is_none() {
        return;
    }
    // A joined game steps nothing: it follows what the host sends.
    if joined_game(world) {
        net::follow(world, dt);
        carry(world);
        return;
    }
    let s = settings();
    let now = now_s(world);
    let riding = world.resource::<Rails>().riding;
    let ridden = riding.and_then(|r| train_of(world.resource::<Rails>(), r.car));
    // The regulator: the move keys, on an engine's footplate.
    let driven = ridden.filter(|&(id, i)| {
        world.resource::<Rails>().trains[&id].train.cars[i].kind == CarKind::TankEngine
    });
    let regulator = driven
        .and_then(|_| world.get_resource::<WalkingState>())
        .map_or(0.0, |w| w.move_axes().y);
    let ids: Vec<u64> = world.resource::<Rails>().trains.keys().copied().collect();
    let mut met = Vec::new();
    let mut no_steam = false;
    for id in ids {
        let others = others_on(world.resource::<Rails>(), id);
        let is_loaded = ridden.is_some_and(|(r, _)| r == id) && {
            let t = world.resource::<Rails>().trains[&id].train.clone();
            loaded(world, &t)
        };
        let mut rails = world.resource_mut::<Rails>();
        let Rails { tracks, trains, .. } = &mut *rails;
        let Some(r) = trains.get_mut(&id) else {
            continue;
        };
        let Some(laid) = tracks.get(&r.train.track) else {
            continue;
        };
        let mine = driven.is_some_and(|(d, _)| d == id);
        let throttle = if mine { regulator } else { 0.0 };
        if throttle == 0.0 && r.train.speed == 0.0 {
            continue;
        }
        let steaming = r.train.steaming(now);
        no_steam |= mine && throttle != 0.0 && !steaming;
        let stepped = r.train.step(&laid.line, s, throttle, steaming, &others, dt);
        if ridden.is_some_and(|(rid, _)| rid == id) {
            r.ridden_m += stepped.moved_m;
            if is_loaded {
                r.hauled_m += stepped.moved_m;
            }
        }
        if r.train.speed.abs() > 0.02 {
            r.still_s = Some(0.0);
        }
        if let Some(Met::Train(other)) = stepped.met {
            met.push((id, other));
        }
    }
    for (id, other) in met {
        if couple(world, id, other) {
            say(world, &tr("rail.coupled"));
        }
    }
    // "No steam", said once in a while to a driver who opens the regulator.
    let tell = {
        let mut rails = world.resource_mut::<Rails>();
        rails.quiet_s = (rails.quiet_s - dt as f32).max(0.0);
        let tell = no_steam && rails.quiet_s == 0.0;
        if tell {
            rails.quiet_s = 4.0;
        }
        tell
    };
    if tell {
        say(world, &tr("rail.no_steam"));
    }
    carry(world);
    // A train that ran and now stands is written once.
    let mut rested = Vec::new();
    for r in world.resource_mut::<Rails>().trains.values_mut() {
        if r.train.speed.abs() > 0.02 {
            continue;
        }
        if let Some(still) = r.still_s.as_mut() {
            *still += dt as f32;
            if *still >= REST_S {
                r.still_s = None;
                rested.push(r.train.id);
            }
        }
    }
    for id in rested {
        if !write(world, id) {
            warn!("rail: a train at rest was not saved");
        }
    }
    report(world);
}

/// The rider stands in the car, carried with it, the view turned as the
/// car turns.
fn carry(world: &mut World) {
    let s = settings();
    let Some(riding) = world.resource::<Rails>().riding else {
        return;
    };
    let pose = {
        let rails = world.resource::<Rails>();
        let Some((id, i)) = train_of(rails, riding.car) else {
            return;
        };
        let t = &rails.trains[&id].train;
        let Some(laid) = rails.tracks.get(&t.track) else {
            return;
        };
        (t.pose(i, &laid.line, s), t.cars[i].kind)
    };
    let (pose, kind) = pose;
    let (forward, floor) = stand_in(kind);
    let stood = pose.at + pose.forward * forward + pose.up * (floor + f64::from(HALF_HEIGHT));
    let Some(centre) = world
        .get_resource::<PlanetRenderFrame>()
        .map(|f| f.physics_center())
    else {
        return;
    };
    let Some((walker, _)) = walker_feet(world) else {
        return;
    };
    if let Some(mut p) = world.get_mut::<Position>(walker) {
        p.0 = (centre + stood).as_vec3();
    }
    if let Some(mut v) = world.get_mut::<LinearVelocity>(walker) {
        v.0 = Vec3::ZERO;
    }
    // The turn the car took since the last tick, about up.
    let before = world
        .get_resource::<Carried>()
        .and_then(|c| c.0)
        .filter(|(car, _)| *car == riding.car)
        .map(|(_, f)| f);
    if let Some(before) = before {
        let turned = before
            .cross(pose.forward)
            .dot(pose.up)
            .clamp(-1.0, 1.0)
            .asin();
        if let Some(mut w) = world.get_resource_mut::<WalkingState>() {
            w.turn_with(turned as f32);
        }
    }
    world.insert_resource(Carried(Some((riding.car, pose.forward))));
}

/// The car the rider was last carried in and the way it looked then.
#[derive(Resource, Default)]
struct Carried(Option<(u64, DVec3)>);

/// Whole metres ridden and hauled, to the missions (design 24).
fn report(world: &mut World) {
    let (mut ridden, mut hauled) = (0u32, 0u32);
    for r in world.resource_mut::<Rails>().trains.values_mut() {
        let whole = r.ridden_m.floor();
        if whole >= 1.0 {
            ridden += whole as u32;
            r.ridden_m -= whole;
        }
        let whole = r.hauled_m.floor();
        if whole >= 1.0 {
            hauled += whole as u32;
            r.hauled_m -= whole;
        }
    }
    if ridden > 0 {
        world.write_message(Did::new(MissionKind::Travel, TRAIN, ridden));
    }
    if hauled > 0 {
        world.write_message(Did(Happened::new(MissionKind::Haul, TRAIN, hauled)));
    }
}

// ---- Drawing --------------------------------------------------------------------

/// The baked models and the materials, made on first use.
fn looks(world: &mut World) -> Option<Looks> {
    if let Some(l) = world.resource::<Rails>().looks.clone() {
        return Some(l);
    }
    let assets = world.get_resource::<AssetServer>()?.clone();
    let rows: Vec<PropRow> = ron::from_str(RAIL_PROPS_RON)
        .map_err(|e| warn!("rail: rail_props.ron: {e}"))
        .ok()?;
    let baked = crate::models::read_glb(RAIL_PROPS)
        .map_err(|e| warn!("rail: rail_props.glb: {e}"))
        .ok()?;
    let mut by_texture: BTreeMap<String, Handle<StandardMaterial>> = BTreeMap::new();
    let mut textured = |world: &mut World, name: &str| {
        by_texture
            .entry(name.to_string())
            .or_insert_with(|| {
                world
                    .resource_mut::<Assets<StandardMaterial>>()
                    .add(StandardMaterial {
                        base_color_texture: Some(crate::towns::texture(&assets, name)),
                        perceptual_roughness: 0.92,
                        reflectance: 0.2,
                        ..default()
                    })
            })
            .clone()
    };
    world.get_resource::<Assets<StandardMaterial>>()?;
    world.get_resource::<Assets<Mesh>>()?;
    let mut parts: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for row in rows {
        let Some(mesh) = baked.iter().find(|m| m.name == row.model) else {
            warn!("rail: no mesh {}", row.model);
            continue;
        };
        let handle = world.resource_mut::<Assets<Mesh>>().add(mesh.to_mesh());
        let material = textured(world, &row.texture);
        parts.entry(row.part).or_default().push((handle, material));
    }
    let made = Looks {
        parts,
        bed: textured(world, span::BED),
        sleeper: textured(world, span::SLEEPER),
        rail: textured(world, span::RAIL),
    };
    world.resource_mut::<Rails>().looks = Some(made.clone());
    Some(made)
}

fn mesh_of(buf: &Buf) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, buf.positions.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, buf.normals.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, buf.uvs.clone());
    mesh.insert_indices(Indices::U32(buf.indices.clone()));
    mesh
}

/// A model's rotation: its +x along `forward`, its +y up.
fn facing(forward: DVec3, up: DVec3) -> Quat {
    let side = forward.cross(up).normalize_or(up.any_orthonormal_vector());
    let up = side.cross(forward).normalize_or(up);
    DQuat::from_mat3(&DMat3::from_cols(forward, up, side))
        .normalize()
        .as_quat()
}

/// A baked model's meshes, as children of `parent`.
fn add_model(
    world: &mut World,
    parent: Entity,
    looks: &Looks,
    part: &str,
    at: Transform,
) -> Entity {
    let root = world.spawn((at, Visibility::default())).id();
    for (mesh, material) in looks.parts.get(part).into_iter().flatten() {
        let child = world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
            ))
            .id();
        world.entity_mut(root).add_child(child);
    }
    world.entity_mut(parent).add_child(root);
    root
}

/// The ground beside a track's straights, for its platforms: each cell
/// across a side of a track cell, by key, over the sea.
fn tops_beside(world: &World, laid: &Laid) -> BTreeMap<u32, f32> {
    let s = settings();
    let sea = sea_m(world);
    let rail = laid.track.rail_heights(s);
    let mut out = BTreeMap::new();
    for (k, &cell) in laid.track.cells.iter().enumerate() {
        let near = sea + rail[k] + f64::from(s.platform_high_m) + 0.6 - PROBE_UP_M;
        for beside in roads::neighbours(cell) {
            if laid.track.cells.contains(&beside) || out.contains_key(&beside) {
                continue;
            }
            if let Some(top) = cell_top(world, beside, near) {
                out.insert(beside, top);
            }
        }
    }
    out
}

/// Each frame: a track whose cells or platforms changed has its span built
/// again, every car stands where its train is, and its wheels are turned
/// by the distance run.
pub fn draw(world: &mut World) {
    if world.resource::<Rails>().loaded.is_none() {
        return;
    }
    let Some(looks) = looks(world) else {
        return;
    };
    let Some(frame) = world.get_resource::<PlanetRenderFrame>().copied() else {
        return;
    };
    let s = settings();
    let sea = sea_m(world);
    // The platforms beside the tracks near the walker, looked at again now
    // and then: the player builds them from the ground.
    let dt = world.get_resource::<Time>().map_or(0.0, |t| t.delta_secs());
    let look_again = {
        let mut rails = world.resource_mut::<Rails>();
        rails.platforms_in_s -= dt;
        let due = rails.platforms_in_s <= 0.0;
        if due {
            rails.platforms_in_s = PLATFORMS_S;
        }
        due
    };
    let near = walker_feet(world).map(|(_, feet)| feet);
    let ids: Vec<u64> = world.resource::<Rails>().tracks.keys().copied().collect();
    for id in ids {
        let (stale, close) = {
            let laid = &world.resource::<Rails>().tracks[&id];
            (
                laid.stale,
                near.is_some_and(|n| laid.line.nearest(n).1 <= PLATFORMS_NEAR_M),
            )
        };
        if !stale && !(look_again && close) {
            continue;
        }
        let tops = tops_beside(world, &world.resource::<Rails>().tracks[&id]);
        let (built, platforms, entity, ends) = {
            let laid = &world.resource::<Rails>().tracks[&id];
            let top_of = |cell: u32| tops.get(&cell).copied();
            let platforms = span::platforms(&laid.track, s, &top_of);
            if !laid.stale && platforms == laid.platforms {
                continue;
            }
            let built = span::span(&laid.track, &laid.line, s, sea, &top_of);
            let ends = if laid.line.closed || laid.line.points.len() < 2 {
                Vec::new()
            } else {
                let (a, ta) = laid.line.at(0.0);
                let (b, tb) = laid.line.at(laid.line.length());
                vec![(a, ta), (b, -tb)]
            };
            (built, platforms, laid.entity, ends)
        };
        if let Some(e) = entity
            && let Ok(e) = world.get_entity_mut(e)
        {
            e.despawn();
        }
        let anchor = built.anchor;
        let root = world
            .spawn((
                Name::new("Rail track"),
                Transform::from_translation((frame.center + anchor).as_vec3()),
                Visibility::default(),
                LitByField,
                LitLikeTerrain,
                TrackThing { anchor },
            ))
            .id();
        for (buf, material) in [
            (&built.bed, &looks.bed),
            (&built.sleepers, &looks.sleeper),
            (&built.rails, &looks.rail),
        ] {
            if buf.indices.is_empty() {
                continue;
            }
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh_of(buf));
            let child = world
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                ))
                .id();
            world.entity_mut(root).add_child(child);
        }
        // A buffer stop at each open end, facing the way a train comes.
        for (at, toward) in ends {
            let up = at.normalize_or(DVec3::Y);
            add_model(
                world,
                root,
                &looks,
                "buffer_stop",
                Transform::from_translation((at - anchor).as_vec3())
                    .with_rotation(facing(toward, up)),
            );
        }
        let mut rails = world.resource_mut::<Rails>();
        if let Some(laid) = rails.tracks.get_mut(&id) {
            laid.entity = Some(root);
            laid.platforms = platforms;
            laid.stale = false;
        }
    }
    // The spans ride the render frame.
    let mut spans = world.query::<(&TrackThing, &mut Transform)>();
    for (thing, mut transform) in spans.iter_mut(world) {
        transform.translation = (frame.center + thing.anchor).as_vec3();
    }
    // Every car where its train stands.
    struct Stood {
        car: Car,
        at: DVec3,
        rotation: Quat,
        /// Its wheels' turn, rad, about its own axle.
        turn: f32,
    }
    let stood: Vec<Stood> = {
        let rails = world.resource::<Rails>();
        rails
            .trains
            .values()
            .filter_map(|r| {
                let laid = rails.tracks.get(&r.train.track)?;
                Some((r, laid))
            })
            .flat_map(|(r, laid)| {
                let t = &r.train;
                t.cars.iter().enumerate().map(move |(i, car)| {
                    let pose = t.pose(i, &laid.line, s);
                    let run = t.run_m * t.facing * if car.flipped { -1.0 } else { 1.0 };
                    let radius = f64::from(car.kind.spec(s).wheel_m);
                    Stood {
                        car: *car,
                        at: pose.at,
                        rotation: facing(pose.forward, pose.up),
                        turn: (-(run / radius) % std::f64::consts::TAU) as f32,
                    }
                })
            })
            .collect()
    };
    let known: Vec<(u64, Entity)> = world
        .resource::<Rails>()
        .cars
        .iter()
        .map(|(k, v)| (*k, *v))
        .collect();
    for (id, entity) in known {
        if !stood.iter().any(|c| c.car.id == id) {
            if let Ok(e) = world.get_entity_mut(entity) {
                e.despawn();
            }
            world.resource_mut::<Rails>().cars.remove(&id);
        }
    }
    for c in stood {
        let spec = c.car.kind.spec(s);
        let thing = CarThing {
            id: c.car.id,
            kind: c.car.kind,
            hold: spec.hold,
            at: c.at,
        };
        let place =
            Transform::from_translation((frame.center + c.at).as_vec3()).with_rotation(c.rotation);
        let entity = world.resource::<Rails>().cars.get(&c.car.id).copied();
        let entity = match entity.filter(|e| world.get_entity(*e).is_ok()) {
            Some(e) => {
                world.entity_mut(e).insert((place, thing));
                e
            }
            None => {
                let root = world
                    .spawn((
                        Name::new(c.car.kind.name().into_string()),
                        place,
                        Visibility::default(),
                        LitByField,
                        LitLikeTerrain,
                        thing,
                    ))
                    .id();
                add_model(
                    world,
                    root,
                    &looks,
                    c.car.kind.model(),
                    Transform::default(),
                );
                let (axles, wheel): (&[f32], &str) = match c.car.kind {
                    CarKind::TankEngine => (&ENGINE_AXLES, "rail_wheel_drive"),
                    CarKind::Coach => (&COACH_AXLES, "rail_wheel_carry"),
                    CarKind::Wagon => (&WAGON_AXLES, "rail_wheel_carry"),
                };
                for &x in axles {
                    let set = add_model(
                        world,
                        root,
                        &looks,
                        wheel,
                        Transform::from_xyz(x, spec.wheel_m, 0.0),
                    );
                    world.entity_mut(set).insert(WheelSet {
                        radius: spec.wheel_m,
                    });
                }
                world.resource_mut::<Rails>().cars.insert(c.car.id, root);
                root
            }
        };
        let sets: Vec<Entity> = world
            .get::<Children>(entity)
            .map(|ch| ch.iter().collect())
            .unwrap_or_default();
        for set in sets {
            if world.get::<WheelSet>(set).is_some_and(|w| w.radius > 0.0)
                && let Some(mut transform) = world.get_mut::<Transform>(set)
            {
                transform.rotation = Quat::from_rotation_z(c.turn);
            }
        }
    }
}

#[cfg(test)]
mod tests;
