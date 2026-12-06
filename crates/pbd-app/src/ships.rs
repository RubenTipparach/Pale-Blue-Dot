//! Hex ships in the game (`vehicle-yards` 11.1, 11.2, 11.4): laid down on a
//! finished shipyard's keel blocks, afloat on whatever water is under them,
//! drawn from their cells, walked on and steered.
//!
//! The ships' records are the save's ships file (`ShipFile`, written whole
//! through `WorldSave::snapshot_ships`); each opened record is an entity
//! with its [`HexShip`]. The rules are the core's: `hex_ship::lay` for
//! laying down, `hex_ship::afloat` for the step, `hex_ship::deck` for the
//! walker's decks. Positions are the body's frame in f64 (the planet's
//! centre the origin), as every craft's; a deck the walker meets is a local
//! frame, moved through the origin.

use crate::construction::{PlannerData, Sites};
use crate::dock::{Yard, cell_foot};
use crate::planet::{PlanetContact, PlanetRenderFrame, planet_radius};
use crate::saves::WorldSave;
use crate::sea::Sea;
use bevy::prelude::*;
use pbd_core::DVec3;
use pbd_core::building::Piece;
use pbd_core::building::shipyard::Part;
use pbd_core::inventory::{Item, Slots};
use pbd_core::records::Author;
use pbd_core::settlement::pieces::{BuildingSolids, Frame, Meshes};
use pbd_core::vehicle::hex_ship::Block;
use pbd_core::vehicle::hex_ship::ShipCell;
use pbd_core::vehicle::hex_ship::afloat::{Afloat, Env, Helm};
use pbd_core::vehicle::hex_ship::breaking::{self, PlaceRefused, ShipEdit};
use pbd_core::vehicle::hex_ship::build::{NotStruck, ShipSite};
use pbd_core::vehicle::hex_ship::float::Surface;
use pbd_core::vehicle::hex_ship::lay::{self, Berth, Refused};
use pbd_core::vehicle::hex_ship::record::{SHIP_RECORD_VERSION, ShipFile, ShipPose, ShipRecord};
use pbd_core::vehicle::hex_ship::{ShipConfig, ShipDesign, deck, float};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Substeps a ship takes per fixed tick, as a craft does.
pub const SUBSTEPS: u32 = 4;
/// How far either side of a keel block's middle its top bears, metres: the
/// baked block's half width.
pub const KEEL_BLOCK_HALF_M: f64 = 0.9;
/// How near a dock's keel line a ship stands to be shored while dry, and
/// to be on its blocks, metres.
pub const DOCK_REACH_M: f64 = 16.0;
/// A ship's frame in the save.
pub const FRAME: &str = "planet:0";
/// How still a ship must be, and for how long, to count as at rest.
const REST_SPEED: f64 = 0.03;
const REST_S: f32 = 2.0;
/// A resting ship is stepped once in this many ticks, to see whether
/// anything has moved it (the dock flooding under it).
const SLEEP_CHECK_TICKS: u32 = 30;

/// The block set, the ships not in the world (a record this build cannot
/// open, written back as it was read), and whether a write is owed.
#[derive(Resource)]
pub struct Ships {
    pub config: Arc<ShipConfig>,
    pub next_id: u64,
    pub held: Vec<ShipRecord>,
    /// Ships just laid down, written and waiting to be put in the world.
    pub laid: Vec<ShipRecord>,
    /// Ships being built in a dock, layer by layer (design 18).
    pub sites: Vec<ShipSite>,
    /// Bumped by every change to `sites`, for their ghosts.
    pub sites_rev: u64,
    pub spawned: bool,
    pub dirty: bool,
}

impl Default for Ships {
    fn default() -> Self {
        Self {
            config: Arc::new(ShipConfig::shipped().expect("ships.ron is valid")),
            next_id: 1,
            held: Vec::new(),
            laid: Vec::new(),
            sites: Vec::new(),
            sites_rev: 0,
            spawned: false,
            dirty: false,
        }
    }
}

/// A ship in the world.
#[derive(Component)]
pub struct HexShip {
    pub id: u64,
    pub design: ShipDesign,
    pub afloat: Afloat,
    /// Its telegraph and rudder as ordered.
    pub helm: Helm,
    /// Who it belongs to, as its record keeps it.
    pub owner: Option<String>,
    /// Its cells placed and broken since it was laid, with who changed
    /// them (design 14).
    pub edits: Vec<ShipEdit>,
    still: f32,
    pub rested: bool,
    dozing: u32,
}

impl HexShip {
    pub fn new(id: u64, config: &ShipConfig, design: ShipDesign, pose: ShipPose) -> Self {
        let afloat = Afloat::new(config, &design, pose);
        Self {
            id,
            design,
            afloat,
            helm: Helm::default(),
            owner: None,
            edits: Vec::new(),
            still: 0.0,
            rested: false,
            dozing: 0,
        }
    }

    pub fn record(&self, config: &ShipConfig) -> ShipRecord {
        let mut r = ShipRecord::new(self.id, config, &self.design, FRAME, self.afloat.pose());
        r.owner = self.owner.clone();
        r.edits = self.edits.clone();
        r
    }
}

impl Ships {
    /// Every ship as the save holds them: the world's and the held, by id.
    pub fn file<'a>(&self, ships: impl Iterator<Item = &'a HexShip>) -> ShipFile {
        self.file_of(ships.map(|s| s.record(&self.config)).collect())
    }

    /// The file of these records and the held ones.
    pub fn file_of(&self, records: Vec<ShipRecord>) -> ShipFile {
        let mut out: Vec<ShipRecord> = records
            .into_iter()
            .chain(self.held.iter().cloned())
            .collect();
        out.sort_by_key(|r| r.id);
        let top = out.iter().map(|r| r.id + 1).max().unwrap_or(1);
        ShipFile {
            version: SHIP_RECORD_VERSION,
            next_id: self.next_id.max(top),
            ships: out,
            sites: self.sites.clone(),
        }
    }
}

/// A keel block's top: its middle on the planet's up, and the top's
/// radius, body frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeelTop {
    pub up: DVec3,
    pub radius: f64,
}

/// The keel blocks of every finished shipyard, as the ships' ground reads
/// them; the dock's water and state are the dock's.
#[derive(Resource, Default, Clone)]
pub struct KeelBlocks(pub Vec<KeelTop>);

impl KeelBlocks {
    /// The ground under `p` with the keel blocks on it: a block's top where
    /// `p` is over one.
    pub fn ground(&self, p: DVec3, under: f64) -> f64 {
        let r = p.length();
        let mut g = under;
        for k in &self.0 {
            let off = p - k.up * p.dot(k.up);
            if off.length() < KEEL_BLOCK_HALF_M && r > k.radius - 3.0 {
                g = g.max(k.radius);
            }
        }
        g
    }

    /// Whether `p` stands in a dock, near its keel line.
    pub fn in_dock(&self, p: DVec3) -> bool {
        self.0
            .iter()
            .any(|k| (p - k.up * p.dot(k.up)).length() < DOCK_REACH_M)
    }
}

/// The keel blocks' height as baked, metres.
pub fn keel_block_m() -> f64 {
    crate::yard_props::part_height(pbd_core::building::cut::KEEL_BLOCK).map_or(1.1, f64::from)
}

/// A yard's keel blocks' tops, built or not, along its keel line, landward
/// first.
pub fn keel_tops(yard: &Yard) -> Vec<KeelTop> {
    let Some(plan) = yard.site.body.shipyard.as_ref() else {
        return Vec::new();
    };
    let floor = yard.preset.floor(plan.sea);
    let mut keel = yard.laid.layout.keel.clone();
    keel.sort_by(|a, b| {
        pbd_core::building::plan::middle(*a)
            .0
            .total_cmp(&pbd_core::building::plan::middle(*b).0)
    });
    keel.into_iter()
        .filter_map(|c| {
            let (up, at) = cell_foot(yard.laid.key(c), floor)?;
            let radius =
                f64::from(at.length() + pbd_core::building::cut::FLOOR_LIFT_M) + keel_block_m();
            Some(KeelTop {
                up: up.as_dvec3(),
                radius,
            })
        })
        .collect()
}

/// Every finished shipyard's built keel blocks.
pub fn keel_blocks(sites: &Sites, data: &PlannerData, built: &BTreeMap<u64, Piece>) -> KeelBlocks {
    let mut out = Vec::new();
    for &id in sites.by_id.keys() {
        let Some(yard) = Yard::of(sites, &data.presets, id) else {
            continue;
        };
        if yard.built(built, Part::KeelBlock).is_none() {
            continue;
        }
        out.extend(keel_tops(&yard));
    }
    KeelBlocks(out)
}

/// Where a design is laid on a yard's keel blocks: its lowest layer's foot
/// on their tops, its plan's middle over the keel line's middle, its bow
/// toward the gate, upright on the planet's up there.
pub fn lay_pose(yard: &Yard, design: &ShipDesign) -> Option<ShipPose> {
    let tops = keel_tops(yard);
    let (first, last) = (tops.first()?, tops.last()?);
    let (lo, _) = design.layers()?;
    let up = (first.up + last.up).normalize();
    let radius = (first.radius + last.radius) * 0.5;
    let seaward = last.up - first.up;
    let forward = (seaward - up * seaward.dot(up)).normalize_or_zero();
    if forward == DVec3::ZERO {
        return None;
    }
    // Body axes: x starboard, y up, z aft (the bow is -z).
    let x = forward.cross(up);
    let orientation =
        pbd_core::DQuat::from_mat3(&bevy::math::DMat3::from_cols(x, up, -forward)).normalize();
    let n = design.cells.len() as f64;
    let along = design.cells.keys().map(|c| c.x()).sum::<f64>() / n;
    let across = design.cells.keys().map(|c| c.z()).sum::<f64>() / n;
    let middle = float::reference(along, across, f64::from(lo));
    // A hair over the blocks, so it settles onto them.
    let keel = up * (radius + 0.02);
    Some(ShipPose {
        position: keel - orientation * middle,
        orientation,
        velocity: DVec3::ZERO,
        angular_velocity: DVec3::ZERO,
    })
}

/// What laying a ship down did: the pack after, and the ship's id.
#[derive(Debug)]
pub struct LaidDown {
    pub carried: Slots,
    pub id: u64,
    pub record: ShipRecord,
}

/// Lay `design` down at `yard` (`vehicle-yards` 11.1): the core's rule on
/// the berth and the pack, then the pack's line and the ships' file written
/// through the durable path. If the file cannot be written the pack goes
/// back as it was.
#[allow(clippy::too_many_arguments)]
pub fn lay_down(
    save: &mut WorldSave,
    ships: &mut Ships,
    existing: &[ShipRecord],
    yard: &Yard,
    built: &BTreeMap<u64, Piece>,
    dry: bool,
    design: &ShipDesign,
    carried: &Slots,
) -> Result<LaidDown, Refused> {
    let tops = keel_tops(yard);
    let occupied = existing.iter().chain(&ships.held).any(|r| {
        let p = DVec3::from(r.position);
        tops.iter()
            .any(|k| (p - k.up * p.dot(k.up)).length() < DOCK_REACH_M)
    });
    let berth = Berth {
        working: yard.working(built),
        dry,
        occupied,
    };
    // Debug mode (`debug-mode`): every block is had and none is taken.
    let free = crate::debug_mode::on();
    let have = |b: pbd_core::vehicle::hex_ship::Block| {
        if free {
            u32::MAX
        } else {
            carried.count(Item::Good(b.good()))
        }
    };
    let bill = lay::check_lay(&ships.config, design, berth, &have)?;
    let pose = lay_pose(yard, design).ok_or(Refused::Unfinished)?;
    let mut after = carried.clone();
    for (block, n) in bill.iter().filter(|_| !free) {
        let taken = after.take_item(Item::Good(block.good()), *n as u16);
        debug_assert!(taken);
    }
    let id = ships
        .next_id
        .max(existing.iter().map(|r| r.id + 1).max().unwrap_or(1));
    let record = ShipRecord::new(id, &ships.config, design, FRAME, pose);
    let mut file = ShipFile {
        version: SHIP_RECORD_VERSION,
        next_id: id + 1,
        ships: existing.to_vec(),
        sites: ships.sites.clone(),
    };
    file.ships.extend(ships.held.iter().cloned());
    file.ships.push(record.clone());
    file.ships.sort_by_key(|r| r.id);
    if !save.record_pack(&after) {
        return Err(Refused::Unfinished);
    }
    if !save.snapshot_ships(&file) {
        save.record_pack(carried);
        return Err(Refused::Unfinished);
    }
    ships.next_id = id + 1;
    Ok(LaidDown {
        carried: after,
        id,
        record,
    })
}

/// Set `design` out in `yard`'s dock as a ship to build (`vehicle-yards`
/// design 18): the yard, the dock and the design checked as laying down
/// checks them, but nothing taken from the pack; every layer is a ghost
/// struck later. A yard with a ship already being built takes the new
/// design over it: the layers it keeps stay built, the rest are ghosts
/// again and the blocks of any built layer it drops go back to the pack.
/// Written through the durable path; the pack after, and the site.
#[allow(clippy::too_many_arguments)]
pub fn set_out(
    save: &mut WorldSave,
    ships: &mut Ships,
    existing: &[ShipRecord],
    yard: &Yard,
    built: &BTreeMap<u64, Piece>,
    dry: bool,
    design: &ShipDesign,
    carried: &Slots,
) -> Result<(Slots, ShipSite), Refused> {
    let tops = keel_tops(yard);
    let occupied = existing.iter().chain(&ships.held).any(|r| {
        let p = DVec3::from(r.position);
        tops.iter()
            .any(|k| (p - k.up * p.dot(k.up)).length() < DOCK_REACH_M)
    });
    let at = ships.sites.iter().position(|s| s.yard == yard.id);
    // A ship being built keeps its dock dry: its own design changes
    // without draining it again.
    let berth = Berth {
        working: yard.working(built),
        dry: dry || at.is_some(),
        occupied,
    };
    lay::check_lay(&ships.config, design, berth, &|_| u32::MAX)?;
    let pose = lay_pose(yard, design).ok_or(Refused::Unfinished)?;
    let mut after = carried.clone();
    let site = match at {
        Some(i) => {
            let mut site = ships.sites[i].clone();
            for (block, n) in site.redesign(design, pose) {
                // Debug mode took nothing, so gives nothing back.
                if crate::debug_mode::on() {
                    continue;
                }
                let left = after.give(Item::Good(block.good()), n as u16);
                if left > 0 {
                    return Err(Refused::PackFull);
                }
            }
            site
        }
        None => ShipSite::new(yard.id, &ships.config, design, pose),
    };
    let mut sites = ships.sites.clone();
    match at {
        Some(i) => sites[i] = site.clone(),
        None => sites.push(site.clone()),
    }
    if !write_sites(save, ships, existing, sites, None, &after, carried) {
        return Err(Refused::Unfinished);
    }
    Ok((after, site))
}

/// The ships file with `sites` (and a ship just finished) written with the
/// pack after it. The pack goes back as it was if the file is refused.
fn write_sites(
    save: &mut WorldSave,
    ships: &mut Ships,
    existing: &[ShipRecord],
    sites: Vec<ShipSite>,
    finished: Option<&ShipRecord>,
    after: &Slots,
    carried: &Slots,
) -> bool {
    let mut file = ShipFile {
        version: SHIP_RECORD_VERSION,
        next_id: ships
            .next_id
            .max(existing.iter().map(|r| r.id + 1).max().unwrap_or(1)),
        ships: existing.to_vec(),
        sites: sites.clone(),
    };
    file.ships.extend(ships.held.iter().cloned());
    if let Some(r) = finished {
        file.next_id = file.next_id.max(r.id + 1);
        file.ships.push(r.clone());
    }
    file.ships.sort_by_key(|r| r.id);
    if !save.record_pack(after) {
        return false;
    }
    if !save.snapshot_ships(&file) {
        save.record_pack(carried);
        return false;
    }
    ships.next_id = file.next_id;
    ships.sites = sites;
    ships.sites_rev += 1;
    true
}

/// What striking a ship's layer did.
#[derive(Debug, PartialEq)]
pub enum Struck {
    /// The layer stands; layers are left.
    Layer,
    /// The last layer: the ship, in the world from its record.
    Ship(u64),
}

/// Strike `layer` of the ship being built at `yard` finished (design
/// 18), its blocks already taken into `after`: the order rule, then the
/// site, or the ship it becomes with its last layer, written with the pack
/// through the durable path.
pub fn strike_layer(
    save: &mut WorldSave,
    ships: &mut Ships,
    existing: &[ShipRecord],
    yard: u64,
    layer: i32,
    after: &Slots,
    carried: &Slots,
) -> Result<Struck, NotStruck> {
    let Some(i) = ships.sites.iter().position(|s| s.yard == yard) else {
        return Err(NotStruck::NoLayer);
    };
    let mut site = ships.sites[i].clone();
    site.strike(layer)?;
    let mut sites = ships.sites.clone();
    let id = ships
        .next_id
        .max(existing.iter().map(|r| r.id + 1).max().unwrap_or(1));
    let finished = site.complete(id, &ships.config, FRAME);
    if finished.is_some() {
        sites.remove(i);
    } else {
        sites[i] = site;
    }
    if !write_sites(
        save,
        ships,
        existing,
        sites,
        finished.as_ref(),
        after,
        carried,
    ) {
        return Err(NotStruck::NoLayer);
    }
    Ok(match finished {
        Some(record) => {
            ships.laid.push(record);
            Struck::Ship(id)
        }
        None => Struck::Layer,
    })
}

/// A ship-frame point of a site, in the body's frame.
pub fn site_point(site: &ShipSite, p: DVec3) -> DVec3 {
    let pose = site.pose();
    pose.position + pose.orientation * p
}

/// A cell's middle on a site, the body's frame.
pub fn site_cell(site: &ShipSite, c: ShipCell) -> DVec3 {
    site_point(site, float::cell_foot(c) + DVec3::Y * 0.5)
}

/// The middle of a site's layer, the body's frame: where its marker and
/// the compass's tick point.
pub fn site_layer_middle(site: &ShipSite, layer: i32) -> Option<DVec3> {
    let cells: Vec<ShipCell> = site
        .cells
        .iter()
        .filter(|(c, _)| c.layer == layer)
        .map(|(c, _)| *c)
        .collect();
    let n = cells.len() as f64;
    (n > 0.0).then(|| cells.iter().map(|c| site_cell(site, *c)).sum::<DVec3>() / n)
}

/// What F on a ship site does from `eye` looking along `look` (design 18;
/// the owner: "instead of this message pop up 'finish layer below' just
/// build it bro"): `None` unless the look meets one of its unbuilt cells
/// within a few reaches; then its lowest unbuilt layer, `Ok` when the
/// nearest of that layer's cells is within `reach_m` of the eye, or how far
/// it is.
pub fn strike_target(
    site: &ShipSite,
    eye: Vec3,
    look: Vec3,
    reach_m: f32,
) -> Option<Result<i32, f32>> {
    let layer = site.current()?;
    let (_, ghost) = site.split();
    let r = pbd_core::vehicle::hex_ship::CELL_R as f32;
    let looked = ghost.cells.keys().any(|c| {
        let at = site_cell(site, *c).as_vec3();
        let along = (at - eye).dot(look);
        let off = (at - eye - look * along).length();
        along > 0.0 && along <= 3.0 * reach_m + r && off <= r
    });
    if !looked {
        return None;
    }
    let near = ghost
        .cells
        .keys()
        .filter(|c| c.layer == layer)
        .map(|c| (site_cell(site, *c).as_vec3().distance(eye) - r).max(0.0))
        .fold(f32::INFINITY, f32::min);
    Some(if near <= reach_m {
        Ok(layer)
    } else {
        Err(near)
    })
}

/// The layer a site's crane hook works (`vehicle-yards` design 21): its
/// lowest unbuilt layer, `Ok` within `reach_m` of the hook's platform,
/// else how far it is. None for a finished site.
pub fn hook_target(site: &ShipSite, hook: Vec3, reach_m: f32) -> Option<Result<i32, f32>> {
    let layer = site.current()?;
    let (_, ghost) = site.split();
    let r = pbd_core::vehicle::hex_ship::CELL_R as f32;
    let near = ghost
        .cells
        .keys()
        .filter(|c| c.layer == layer)
        .map(|c| (site_cell(site, *c).as_vec3().distance(hook) - r).max(0.0))
        .fold(f32::INFINITY, f32::min);
    Some(if near <= reach_m {
        Ok(layer)
    } else {
        Err(near)
    })
}

/// Whether a ship is being built in yard `yard`'s dock, as the ships file
/// in the save holds it: its dock is not flooded round the ghosts
/// (design 18).
pub fn building_in(save: &WorldSave, yard: u64) -> bool {
    save.ships
        .as_ref()
        .is_some_and(|f| f.sites.iter().any(|s| s.yard == yard))
}

/// The water over a body-frame point, as a ship floats on it: the column
/// tier's water where it is resident (the sea's sheet where that water is
/// the sea's, a river's or a lake's own surface over it, none in a dry
/// dock), and the sea under the sea's level off the tier.
pub fn water_at(contact: Option<&PlanetContact>, sea_radius: f64, p: DVec3) -> Option<Surface> {
    let up = p.normalize_or(DVec3::Y);
    let still = |radius| {
        Some(Surface {
            radius,
            velocity: DVec3::ZERO,
        })
    };
    match contact {
        Some(contact) if contact.finest_cell(up.as_vec3()).is_some() => {
            let top = [p, p - up * 0.5, p - up * 1.0, p - up * 2.0]
                .into_iter()
                .find_map(|q| contact.drawn_water(q.as_vec3()).flatten())?;
            let sea_top = pbd_core::column::layer_altitude(crate::planet::column::sea_layer());
            if top <= sea_top + 0.25 {
                still(sea_radius)
            } else {
                still(f64::from(planet_radius() + top))
            }
        }
        _ => (crate::vehicles::ground_under(contact, p) < sea_radius).then_some(Surface {
            radius: sea_radius,
            velocity: DVec3::ZERO,
        }),
    }
}

/// Open the save's ships into the world, once a world.
pub fn spawn_ships(world: &mut World) {
    // A ship just laid down: into the world from its record.
    let laid = world
        .get_resource_mut::<Ships>()
        .map(|mut s| std::mem::take(&mut s.laid))
        .unwrap_or_default();
    for record in laid {
        let config = world.resource::<Ships>().config.clone();
        if let Ok((design, pose)) = record.open(&config) {
            spawn_ship(world, HexShip::new(record.id, &config, design, pose));
        }
    }
    if world.get_resource::<Ships>().is_none_or(|s| s.spawned) {
        return;
    }
    let Some(file) = world.get_resource::<WorldSave>().map(|s| s.ships.clone()) else {
        return;
    };
    let config = world.resource::<Ships>().config.clone();
    let mut held = Vec::new();
    let mut next_id = 1;
    for record in file.iter().flat_map(|f| f.ships.iter()) {
        next_id = next_id.max(record.id + 1);
        match record.open(&config) {
            Ok((design, pose)) => {
                let mut ship = HexShip::new(record.id, &config, design, pose);
                ship.owner = record.owner.clone();
                ship.edits = record.edits.clone();
                spawn_ship(world, ship);
            }
            Err(why) => {
                warn!("{why}: kept in the save, not in the world");
                held.push(record.clone());
            }
        }
    }
    let mut ships = world.resource_mut::<Ships>();
    ships.next_id = next_id.max(file.as_ref().map_or(1, |f| f.next_id));
    ships.held = held;
    ships.sites = file.map(|f| f.sites.clone()).unwrap_or_default();
    ships.sites_rev += 1;
    ships.spawned = true;
}

/// The meshes a design's cells are drawn with, by texture: one mesher for
/// a ship afloat and the builder's preview (`debug-mode`, the preview).
pub fn design_meshes(config: &ShipConfig, design: &ShipDesign) -> Meshes {
    let repeats = crate::towns::load_repeats();
    deck::mesh(config, design, &|name| {
        repeats.get(name).copied().unwrap_or(2.0)
    })
}

/// A ship's entity, drawn from its cells.
pub fn spawn_ship(world: &mut World, ship: HexShip) -> Entity {
    let meshes = {
        let config = world.resource::<Ships>().config.clone();
        design_meshes(&config, &ship.design)
    };
    let root = world
        .spawn((
            Name::new("Hex ship"),
            ship,
            crate::field_light::LitByField,
            crate::field_light::LitLikeTerrain,
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    draw_cells(world, root, &meshes);
    root
}

/// A design's cells drawn under `root` in the town's lit materials.
pub fn draw_cells(world: &mut World, root: Entity, meshes: &Meshes) {
    let parts: Vec<(Mesh, Handle<Image>)> = {
        let assets = world.resource::<AssetServer>();
        meshes
            .iter()
            .filter(|(_, b)| !b.positions.is_empty())
            .map(|(name, buf)| {
                (
                    crate::towns::to_mesh(buf),
                    crate::towns::texture(assets, name),
                )
            })
            .collect()
    };
    for (mesh, image) in parts {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = crate::towns::town_material(world, Some(image), false);
        let child = world
            .spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::default()))
            .id();
        world.entity_mut(root).add_child(child);
    }
}

/// Why a ship's block was not broken (design 14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotBroken {
    /// No such ship or cell.
    Gone,
    /// The pack has no room for its good.
    NoRoom,
}

/// Break `cell` out of `ship` for `author` (`vehicle-yards` design 14):
/// the block's good to the pack, the ship solved and drawn again from the
/// cells left (or gone with its last), and the ships file written at once
/// through the durable path. Returns what was broken.
pub fn apply_break(
    world: &mut World,
    ship: Entity,
    cell: ShipCell,
    author: &Author,
) -> Result<breaking::Broken, NotBroken> {
    let config = world
        .get_resource::<Ships>()
        .ok_or(NotBroken::Gone)?
        .config
        .clone();
    let block = world
        .get::<HexShip>(ship)
        .and_then(|s| s.design.at(cell))
        .ok_or(NotBroken::Gone)?;
    // Room in the pack first: the good is never lost.
    if let Some(mut hotbar) = world.get_resource_mut::<crate::hotbar::Hotbar>() {
        let mut carried = hotbar.0.clone();
        if carried.give(Item::Good(block.good()), 1) > 0 {
            return Err(NotBroken::NoRoom);
        }
        hotbar.0 = carried.clone();
        // The pack's line, through the save's own path.
        if let Some(mut save) = world.get_resource_mut::<WorldSave>() {
            save.record_pack(&carried);
        }
    }
    let out = {
        let mut hex = world.get_mut::<HexShip>(ship).ok_or(NotBroken::Gone)?;
        let out = breaking::break_cell(&mut hex.design, cell, author).ok_or(NotBroken::Gone)?;
        hex.edits.push(out.edit.clone());
        out
    };
    if out.gone {
        gone(world, ship);
    } else {
        refit(world, ship, &config);
    }
    write_now(world);
    info!(
        "SHIP block {:?} broken out of a ship by {}{}",
        out.edit.cell,
        out.edit.by,
        if out.gone { ": the ship is gone" } else { "" }
    );
    Ok(out)
}

/// Why a block was not placed on a ship.
#[derive(Clone, Debug, PartialEq)]
pub enum NotPlaced {
    Gone,
    /// The pack holds none of it.
    NoBlock,
    Refused(PlaceRefused),
}

/// Place `block` from the pack into `cell` of `ship` for `author`
/// (design 14): only in a shipyard, beside the ship and keeping it valid
/// (`breaking::may_place`); the good taken, the ship solved and drawn
/// again, and the ships file written at once.
pub fn apply_place(
    world: &mut World,
    ship: Entity,
    cell: ShipCell,
    block: Block,
    in_yard: bool,
    author: &Author,
) -> Result<ShipEdit, NotPlaced> {
    let config = world
        .get_resource::<Ships>()
        .ok_or(NotPlaced::Gone)?
        .config
        .clone();
    {
        let hex = world.get::<HexShip>(ship).ok_or(NotPlaced::Gone)?;
        breaking::may_place(&config, &hex.design, cell, block, in_yard)
            .map_err(NotPlaced::Refused)?;
    }
    {
        let mut hotbar = world
            .get_resource_mut::<crate::hotbar::Hotbar>()
            .ok_or(NotPlaced::NoBlock)?;
        let mut carried = hotbar.0.clone();
        if !carried.take_item(Item::Good(block.good()), 1) {
            return Err(NotPlaced::NoBlock);
        }
        hotbar.0 = carried.clone();
        if let Some(mut save) = world.get_resource_mut::<WorldSave>() {
            save.record_pack(&carried);
        }
    }
    let edit = {
        let mut hex = world.get_mut::<HexShip>(ship).ok_or(NotPlaced::Gone)?;
        let edit = breaking::place_cell(&mut hex.design, cell, block, author);
        hex.edits.push(edit.clone());
        edit
    };
    refit(world, ship, &config);
    write_now(world);
    info!("SHIP block {block:?} placed at {cell:?} by {}", edit.by);
    Ok(edit)
}

/// A ship gone with its last cell: its deck, its helm and its entity.
fn gone(world: &mut World, ship: Entity) {
    if let Some(mut decks) = world.get_resource_mut::<ShipDecks>() {
        decks.list.retain(|d| d.ship != ship);
        if decks.carrying == Some(ship) {
            decks.carrying = None;
        }
    }
    if let Some(mut helm) = world.get_resource_mut::<AtHelm>()
        && helm.0 == Some(ship)
    {
        helm.0 = None;
    }
    world.entity_mut(ship).despawn();
}

/// A ship whose cells changed: floated about the same reference point and
/// motion by the new cells, its deck cut again and its cells drawn again.
fn refit(world: &mut World, ship: Entity, config: &ShipConfig) {
    let meshes = {
        let Some(mut hex) = world.get_mut::<HexShip>(ship) else {
            return;
        };
        let pose = hex.afloat.pose();
        hex.afloat = Afloat::new(config, &hex.design, pose);
        hex.rested = false;
        hex.still = 0.0;
        hex.dozing = 0;
        let repeats = crate::towns::load_repeats();
        deck::mesh(config, &hex.design, &|name| {
            repeats.get(name).copied().unwrap_or(2.0)
        })
    };
    if let Some(mut decks) = world.get_resource_mut::<ShipDecks>() {
        decks.list.retain(|d| d.ship != ship);
    }
    world.entity_mut(ship).despawn_related::<Children>();
    if world.get_resource::<AssetServer>().is_some() {
        draw_cells(world, ship, &meshes);
    }
}

/// Write the ships file now, through the durable path.
pub fn write_now(world: &mut World) {
    let mut query = world.query::<&HexShip>();
    let records: Vec<ShipRecord> = {
        let Some(fleet) = world.get_resource::<Ships>() else {
            return;
        };
        let config = fleet.config.clone();
        query.iter(world).map(|s| s.record(&config)).collect()
    };
    let file = world.resource::<Ships>().file_of(records);
    let written = world
        .get_resource_mut::<WorldSave>()
        .is_some_and(|mut save| save.snapshot_ships(&file));
    if let Some(mut fleet) = world.get_resource_mut::<Ships>() {
        fleet.dirty = !written;
    }
}

/// Take this world's ships out of it, for loading another: their file for
/// the leaving world's save.
pub fn put_away(world: &mut World) -> Option<ShipFile> {
    let config = world.get_resource::<Ships>()?.config.clone();
    let mut query = world.query::<(Entity, &HexShip)>();
    let list: Vec<(Entity, ShipRecord)> = query
        .iter(world)
        .map(|(e, s)| (e, s.record(&config)))
        .collect();
    let file = {
        let ships = world.resource::<Ships>();
        ships
            .spawned
            .then(|| ships.file_of(list.iter().map(|(_, r)| r.clone()).collect()))
    };
    for (e, _) in list {
        world.entity_mut(e).despawn();
    }
    if let Some(mut ships) = world.get_resource_mut::<Ships>() {
        ships.spawned = false;
        ships.dirty = false;
        ships.held.clear();
        ships.sites.clear();
        ships.sites_rev += 1;
        ships.next_id = 1;
    }
    if let Some(mut decks) = world.get_resource_mut::<ShipDecks>() {
        decks.list.clear();
    }
    file
}

/// The orders of the ship whose helm the walker holds, and which.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct AtHelm(pub Option<Entity>);

/// Everything round the ships the step reads.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ShipWorld<'w> {
    sea: Option<Res<'w, Sea>>,
    contact: Option<Res<'w, PlanetContact>>,
    keels: Option<Res<'w, KeelBlocks>>,
    scene: Option<Res<'w, crate::CelestialScene>>,
    physics: Option<Res<'w, crate::PhysicsFrame>>,
    frame: Option<Res<'w, PlanetRenderFrame>>,
}

/// One ship's tick: stepped at its substeps, held back where it left its
/// domain, and its rest noted for the save.
pub fn step_ship(ship: &mut HexShip, dt: f64, env: &Env) -> bool {
    let before = ship.afloat.clone();
    let h = dt / f64::from(SUBSTEPS);
    for _ in 0..SUBSTEPS {
        ship.afloat.step(h, env, ship.helm);
    }
    if !ship.afloat.is_finite() {
        warn!("ship {} left its domain; held where it was", ship.id);
        ship.afloat = before;
        ship.afloat.body.velocity = DVec3::ZERO;
        ship.afloat.body.angular_velocity = DVec3::ZERO;
    }
    let body = &ship.afloat.body;
    let still = body.velocity.length() < REST_SPEED && body.angular_velocity.length() < REST_SPEED;
    let mut owed = false;
    if still {
        ship.still += dt as f32;
        if ship.still >= REST_S && !ship.rested {
            ship.rested = true;
            owed = true;
        }
    } else {
        ship.still = 0.0;
        ship.rested = false;
    }
    owed
}

/// Advance every ship one fixed tick.
pub fn step_ships(
    time: Res<Time>,
    world: ShipWorld,
    at_helm: Option<Res<AtHelm>>,
    decks: Option<Res<ShipDecks>>,
    mut ships: Query<(Entity, &mut HexShip)>,
    mut fleet: Option<ResMut<Ships>>,
) {
    let (Some(sea), Some(fleet)) = (world.sea.as_deref(), fleet.as_deref_mut()) else {
        return;
    };
    let dt = time.delta_secs_f64();
    if dt <= 0.0 {
        return;
    }
    let contact = world.contact.as_deref();
    let keels = world.keels.as_deref().cloned().unwrap_or_default();
    let sea_radius = f64::from(sea.radius);
    let water = |p: DVec3| water_at(contact, sea_radius, p);
    let ground = |p: DVec3| keels.ground(p, crate::vehicles::ground_under(contact, p));
    for (entity, mut ship) in &mut ships {
        // Asleep at rest, unless someone is aboard.
        let aboard = at_helm.as_ref().is_some_and(|h| h.0 == Some(entity))
            || decks.as_ref().is_some_and(|d| d.carrying == Some(entity));
        if ship.rested && !aboard {
            ship.dozing += 1;
            if !ship.dozing.is_multiple_of(SLEEP_CHECK_TICKS) {
                continue;
            }
        } else {
            ship.dozing = 0;
        }
        let at = ship.afloat.body.position;
        let gravity = match (&world.scene, &world.frame, &world.physics) {
            (Some(scene), Some(frame), Some(physics)) => scene
                .gravity_at(frame.physics_center() + at + physics.0.origin)
                .acceleration()
                .length(),
            _ => pbd_core::gravity::SURFACE_GRAVITY_MPS2_PER_G,
        };
        let env = Env {
            gravity,
            density: pbd_core::vehicle::SEA_DENSITY,
            water: &water,
            ground: &ground,
            shored: keels.in_dock(at),
        };
        if step_ship(&mut ship, dt, &env) {
            fleet.dirty = true;
        }
    }
}

/// The basin cells of every finished shipyard (design 14: the owner, "by
/// dock I mean shipyard", and a ship must fit the basin: "that would
/// require a bigger yard"): a ship over one is in a shipyard, where its
/// blocks change freely.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct Shipyards(pub std::collections::BTreeSet<u32>);

impl Shipyards {
    /// Whether a body-frame point stands over a shipyard's cell.
    pub fn holds(&self, p: DVec3) -> bool {
        // A direction, taken in f64 before the cast (the floating-origin
        // rule): a query, never a stored position.
        p.try_normalize()
            .and_then(|up| pbd_core::roads::nearest_key(up.as_vec3()))
            .is_some_and(|k| self.0.contains(&k))
    }

    /// Every finished shipyard's footprint.
    pub fn of(sites: &Sites, data: &PlannerData, built: &BTreeMap<u64, Piece>) -> Self {
        let mut out = std::collections::BTreeSet::new();
        for &id in sites.by_id.keys() {
            let Some(yard) = Yard::of(sites, &data.presets, id) else {
                continue;
            };
            if yard.working(built) {
                out.extend(yard.basin().into_iter().map(|(c, _)| c));
            }
        }
        Self(out)
    }
}

/// Keep the keel blocks the ships rest on, and the shipyards' cells, in
/// step with the yards.
pub fn follow_keels(
    sites: Option<Res<Sites>>,
    data: Option<Res<PlannerData>>,
    builds: Option<Res<crate::builds::Builds>>,
    (mut keels, mut yards): (ResMut<KeelBlocks>, ResMut<Shipyards>),
    mut seen: Local<Option<(u64, usize)>>,
) {
    let (Some(sites), Some(data), Some(builds)) = (sites, data, builds) else {
        return;
    };
    let now = (builds.revision, sites.by_id.len());
    if *seen == Some(now) {
        return;
    }
    *seen = Some(now);
    *keels = keel_blocks(&sites, &data, &builds.pieces);
    *yards = Shipyards::of(&sites, &data, &builds.pieces);
}

/// Write the ships when one comes to rest or is laid down, and every so
/// often while one moves.
pub fn save_ships(
    time: Res<Time>,
    ships: Query<&HexShip>,
    fleet: Option<ResMut<Ships>>,
    save: Option<ResMut<WorldSave>>,
    mut due: Local<f32>,
) {
    let (Some(mut fleet), Some(mut save)) = (fleet, save) else {
        return;
    };
    if !fleet.spawned {
        return;
    }
    *due -= time.delta_secs();
    let moving = ships.iter().any(|s| !s.rested);
    if !(fleet.dirty || (moving && *due <= 0.0)) {
        return;
    }
    *due = crate::saves::AUTOSAVE_S;
    let file = fleet.file(ships.iter());
    if save.snapshot_ships(&file) {
        fleet.dirty = false;
    }
}

/// Stand each ship where it is drawn.
pub fn place_ships(
    frame: Option<Res<PlanetRenderFrame>>,
    mut ships: Query<(&HexShip, &mut Transform)>,
) {
    let Some(frame) = frame else {
        return;
    };
    for (ship, mut transform) in &mut ships {
        let reference = ship.afloat.reference();
        transform.translation = (frame.center + reference).as_vec3();
        transform.rotation = ship.afloat.body.orientation.as_quat();
    }
}

/// How a deck moved over the last tick: where its frame was, and is.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub then: Frame,
    pub now: Frame,
}

impl Motion {
    /// Where a local point on the deck went over the last tick.
    pub fn carry(&self, p: Vec3) -> Vec3 {
        self.now.world(self.then.local(p))
    }

    /// Where a direction on the deck turned over the last tick.
    pub fn carry_dir(&self, v: Vec3) -> Vec3 {
        let l = Vec3::new(v.dot(self.then.x), v.dot(self.then.y), v.dot(self.then.z));
        self.now.x * l.x + self.now.y * l.y + self.now.z * l.z
    }

    /// The deck's own velocity at a local point on it over a tick of `dt`.
    pub fn velocity_at(&self, p: Vec3, dt: f32) -> Vec3 {
        if dt > 0.0 {
            (self.carry(p) - p) / dt
        } else {
            Vec3::ZERO
        }
    }
}

/// A ship's decks as the walker meets them: its cells cut once in its
/// frame, the frame a local (physics) one where the ship stands.
#[derive(Clone, Debug)]
pub struct ShipDeck {
    pub ship: Entity,
    pub solids: BuildingSolids,
    pub motion: Motion,
}

/// Every ship's deck, by its ship, and the ship whose deck holds the
/// walker.
#[derive(Resource, Default)]
pub struct ShipDecks {
    pub list: Vec<ShipDeck>,
    pub carrying: Option<Entity>,
}

impl ShipDecks {
    pub fn at(&self, ship: Entity) -> Option<&ShipDeck> {
        self.list.iter().find(|d| d.ship == ship)
    }
}

/// Where a ship stands as a frame in the walker's space: its reference
/// frame's origin and axes, `centre` (the planet's centre in physics
/// space) added in f64.
pub fn ship_frame(afloat: &Afloat, centre: DVec3) -> Frame {
    let o = afloat.body.orientation;
    Frame {
        origin: (centre + afloat.reference()).as_vec3(),
        x: (o * DVec3::X).as_vec3(),
        y: (o * DVec3::Y).as_vec3(),
        z: (o * DVec3::Z).as_vec3(),
    }
}

/// A design's decks cut for the walker, standing in `frame`.
pub fn cut_deck(config: &ShipConfig, design: &ShipDesign, frame: Frame) -> BuildingSolids {
    let (solids, surfaces, reach) = deck::solids(config, design);
    BuildingSolids {
        frame,
        reach_m: reach,
        solids,
        roof_plan: Vec::new(),
        surfaces,
        doors: Vec::new(),
        rooms: Meshes::new(),
        lights: Vec::new(),
        top_m: 0.0,
        furniture: Vec::new(),
    }
}

/// Stand each ship's deck where its ship is after its step, the last
/// tick's frame kept as where it was; cut a deck for a ship that has none
/// and drop one whose ship is gone.
pub fn move_ship_decks(
    decks: Option<ResMut<ShipDecks>>,
    ships: Query<(Entity, &HexShip)>,
    frame: Option<Res<PlanetRenderFrame>>,
    fleet: Option<Res<Ships>>,
    site_decks: Query<(Entity, &SiteDeck)>,
    mut commands: Commands,
) {
    let (Some(mut decks), Some(fleet)) = (decks, fleet) else {
        return;
    };
    let centre = frame.map_or(DVec3::ZERO, |f| f.physics_center());
    decks
        .list
        .retain(|d| ships.get(d.ship).is_ok() || site_decks.get(d.ship).is_ok());
    for (entity, ship) in &ships {
        let now = ship_frame(&ship.afloat, centre);
        if let Some(deck) = decks.list.iter_mut().find(|d| d.ship == entity) {
            deck.motion.then = deck.motion.now;
            deck.motion.now = now;
            deck.solids.frame = now;
            continue;
        }
        let solids = cut_deck(&fleet.config, &ship.design, now);
        decks.list.push(ShipDeck {
            ship: entity,
            solids,
            motion: Motion { then: now, now },
        });
    }
    site_deck_list(&mut decks, &fleet, centre, &site_decks, &mut commands);
}

/// A ship site's built layers as a deck (`vehicle-yards` design 18, the
/// owner: "built ship layers is missing collision, please let me stand"):
/// cut as a finished ship's cells are, in the site's turned frame, on the
/// walker's own deck path; its ghost layers are not in it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteDeck {
    pub yard: u64,
    pub built: u32,
    pub cells: usize,
}

impl SiteDeck {
    pub fn of(site: &ShipSite) -> Self {
        Self {
            yard: site.yard,
            built: site.built,
            cells: site.cells.len(),
        }
    }
}

/// A site's frame in the walker's space, as [`ship_frame`] is a ship's.
pub fn site_frame(site: &ShipSite, centre: DVec3) -> Frame {
    let pose = site.pose();
    let o = pose.orientation;
    Frame {
        origin: (centre + pose.position).as_vec3(),
        x: (o * DVec3::X).as_vec3(),
        y: (o * DVec3::Y).as_vec3(),
        z: (o * DVec3::Z).as_vec3(),
    }
}

/// Keep one deck per ship site with a built layer, cut again whenever its
/// built layers change. A site that has become its ship keeps its deck
/// until the ship's own is in the list, so the walker is never dropped
/// between them and never stands on both.
fn site_deck_list(
    decks: &mut ShipDecks,
    fleet: &Ships,
    centre: DVec3,
    site_decks: &Query<(Entity, &SiteDeck)>,
    commands: &mut Commands,
) {
    let ship_near = |decks: &ShipDecks, at: Vec3, site_e: Entity| {
        decks
            .list
            .iter()
            .any(|d| d.ship != site_e && d.solids.frame.origin.distance(at) < 0.5)
    };
    for (e, key) in site_decks {
        let now = fleet.sites.iter().find(|s| SiteDeck::of(s) == *key);
        if let Some(site) = now {
            let f = site_frame(site, centre);
            if let Some(d) = decks.list.iter_mut().find(|d| d.ship == e) {
                d.motion.then = f;
                d.motion.now = f;
                d.solids.frame = f;
            }
            continue;
        }
        let gone_to_ship = !fleet.sites.iter().any(|s| s.yard == key.yard);
        if gone_to_ship {
            let at = decks
                .list
                .iter()
                .find(|d| d.ship == e)
                .map(|d| d.solids.frame.origin);
            let handed = at.is_none_or(|at| ship_near(decks, at, e));
            if !handed && !fleet.laid.is_empty() {
                // The ship is laid and not in the world yet: hold on.
                continue;
            }
        }
        decks.list.retain(|d| d.ship != e);
        if decks.carrying == Some(e) {
            decks.carrying = None;
        }
        commands.entity(e).despawn();
    }
    for site in fleet.sites.iter().filter(|s| s.built > 0) {
        let key = SiteDeck::of(site);
        if site_decks.iter().any(|(_, k)| *k == key) {
            continue;
        }
        let (built, _) = site.split();
        let f = site_frame(site, centre);
        let e = commands.spawn((Name::new("Ship site deck"), key)).id();
        decks.list.push(ShipDeck {
            ship: e,
            solids: cut_deck(&fleet.config, &built, f),
            motion: Motion { then: f, now: f },
        });
    }
}

/// A rebase of the local origin: every deck's local frames move with it, so
/// its next carry is continuous across the rebase (`world-frames` 10.3).
pub fn rebase_decks(world: &mut World, shift: Vec3) {
    if let Some(mut decks) = world.get_resource_mut::<ShipDecks>() {
        for d in &mut decks.list {
            d.motion.then.origin -= shift;
            d.motion.now.origin -= shift;
            d.solids.frame.origin -= shift;
        }
    }
}

/// How near the wheel the walker takes the helm, metres.
pub const HELM_REACH_M: f32 = 1.8;

/// The wheel's middle in a design's reference frame: a metre over its
/// cell's foot.
pub fn helm_point(design: &ShipDesign) -> Option<Vec3> {
    let (c, _) = design
        .cells
        .iter()
        .find(|(_, b)| **b == pbd_core::vehicle::hex_ship::Block::Helm)?;
    let p = float::reference(c.x(), c.z(), f64::from(c.layer) + 1.0);
    Some(p.as_vec3())
}

/// The orders the helm's keys give this frame: W and S a step of the
/// telegraph each press, A and D the rudder while held (A to port).
pub fn helm_orders(helm: &mut Helm, config: &ShipConfig, keys: &ButtonInput<KeyCode>) {
    if keys.just_pressed(KeyCode::KeyW) {
        helm.step(config, true);
    }
    if keys.just_pressed(KeyCode::KeyS) {
        helm.step(config, false);
    }
    helm.rudder = f64::from(keys.pressed(KeyCode::KeyA) as i8 - keys.pressed(KeyCode::KeyD) as i8);
}

/// F at a ship's wheel takes the helm, and lets it go; held, the walker
/// stands at the wheel (its pace held at nought) and the keys give the
/// orders.
#[allow(clippy::too_many_arguments)]
pub fn helm(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    menu: Option<Res<crate::controls::MenuOpen>>,
    mut at_helm: ResMut<AtHelm>,
    pace: Option<ResMut<crate::walking::Pace>>,
    interact: Option<ResMut<crate::interact::Interact>>,
    walkers: Query<
        (&avian3d::prelude::Position, &crate::walking::GroundState),
        With<crate::walking::Walker>,
    >,
    decks: Res<ShipDecks>,
    mut ships: Query<&mut HexShip>,
    fleet: Res<Ships>,
) {
    let Some(keys) = keys else {
        return;
    };
    let (Some(mut pace), Some(mut interact)) = (pace, interact) else {
        return;
    };
    let let_go =
        |at: &mut AtHelm, pace: &mut crate::walking::Pace, ships: &mut Query<&mut HexShip>| {
            if let Some(mut ship) = at.0.and_then(|e| ships.get_mut(e).ok()) {
                ship.helm.rudder = 0.0;
            }
            at.0 = None;
            pace.cap_mps = None;
        };
    let Ok((position, ground)) = walkers.single() else {
        return;
    };
    let on = match ground.on {
        Some(crate::walking::Piece::Ship(e)) => Some(e),
        _ => None,
    };
    // A helm held from a ship the walker is no longer on is let go.
    if at_helm.0.is_some() && at_helm.0 != on {
        let_go(&mut at_helm, &mut pace, &mut ships);
    }
    let Some(ship_entity) = on else {
        return;
    };
    let Some(deck) = decks.at(ship_entity) else {
        return;
    };
    let Ok(ship) = ships.get(ship_entity) else {
        return;
    };
    let Some(wheel) = helm_point(&ship.design).map(|p| deck.solids.frame.world(p)) else {
        return;
    };
    if position.0.distance(wheel) > HELM_REACH_M + 1.0 {
        return;
    }
    interact.offer(crate::interact::Offer::new(
        crate::interact::Act::Steer,
        pbd_core::vehicle::hex_ship::Block::Helm.good().name(),
    ));
    if menu.is_some_and(|m| m.0) {
        return;
    }
    let pressed = keys.just_pressed(KeyCode::KeyF)
        && crate::interact::may(Some(&interact), crate::interact::Reader::Boats);
    if at_helm.0 == Some(ship_entity) {
        if pressed {
            let_go(&mut at_helm, &mut pace, &mut ships);
            return;
        }
        if let Ok(mut ship) = ships.get_mut(ship_entity) {
            let mut orders = ship.helm;
            helm_orders(&mut orders, &fleet.config, &keys);
            ship.helm = orders;
        }
    } else if pressed {
        at_helm.0 = Some(ship_entity);
        pace.cap_mps = Some(0.0);
        info!("SHIP helm taken on ship {}", ship.id);
    }
}

/// The ships in the game.
pub struct ShipsPlugin;

impl Plugin for ShipsPlugin {
    fn build(&self, app: &mut App) {
        crate::sim_origin::add_rebase_hook(app, rebase_decks);
        app.init_resource::<Ships>()
            .init_resource::<KeelBlocks>()
            .init_resource::<Shipyards>()
            .init_resource::<ShipDecks>()
            .init_resource::<AtHelm>()
            .add_systems(
                Update,
                (spawn_ships, follow_keels, save_ships)
                    .chain()
                    .run_if(crate::world_open),
            )
            .add_systems(FixedUpdate, step_ships)
            .add_systems(Update, helm.run_if(crate::world_open))
            .add_systems(
                PostUpdate,
                place_ships
                    .after(crate::planet::update_planet_frame)
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests;
