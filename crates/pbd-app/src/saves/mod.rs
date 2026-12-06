//! Save slots: what a world is on disk, and the one resource that owns it.
//!
//! A slot is a directory under `saves/` holding `identity.ron`, what the world
//! IS (its seed and every version that shapes it, written once);
//! `edits.v1.log`, the transaction log of everything the player changed; and
//! `world.ron`, the metadata and the pose. [`format`] says what is in them and
//! why; [`writer`] is the thread that puts them there without ever touching a
//! frame.
//!
//! [`WorldSave`] is the resource. It holds the edits in memory - the LOD
//! rebuild reads them, because a fine set built without them would undig every
//! hole the moment the player walked far enough for a new anchor - and it is
//! the only thing in the process that queues a write.

// The journal's format and writer live in `pbd-save`, shared with the
// dedicated server (`multiplayer` design 27).
pub use pbd_save::{format, writer};
pub mod migrate;

use bevy::prelude::*;
use format::{Identity, KEY_VERSION, Record, WorldFile};
use pbd_core::drops::ItemDrop;
use pbd_core::edits::{Edit, Edits};
use pbd_core::inventory::{Equipment, Slots};
use pbd_core::net::ledger::{Ledger, Sequenced};
use pbd_core::records::{Author, Proposal, Record as StoredRecord, Records, Refusal, YieldSet};
use pbd_core::vehicle::aircraft::record::AircraftFile;
use pbd_core::vehicle::hex_ship::record::ShipFile;
use pbd_core::vehicle::record::VehicleFile;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use writer::SaveWriter;

/// What the world is (`world-persistence` decision 3): written once, with a
/// barrier, before anything else in the slot.
pub const IDENTITY: &str = "identity.ron";
/// The log of everything changed, appended to per edit. Version 1 keys each
/// edit by its cell's exact key (`pbd_core::cell_key`); a save with only the
/// old `edits.log` is migrated into it once, on open ([`migrate`]).
pub use pbd_save::LOG;
/// The metadata and the pose, replaced whole on a timer.
pub const WORLD: &str = "world.ron";
/// The simulated atmosphere's state (`pbd_core::atmosphere`), replaced whole
/// on its own, slower timer.
pub const WEATHER: &str = "weather.bin";
/// How often the weather is written, seconds. It is simulated state rather
/// than anything a player did: losing the last minute of it costs a minute of
/// sky, and the simulation carries on from any state it is given.
pub const WEATHER_SAVE_S: f32 = 60.0;
/// Every craft in the world (`pbd_core::vehicle::record`), replaced whole
/// whenever one is made, boarded, left, made fast, cast off or comes to rest,
/// and on the pose's cadence while any moves.
pub const VEHICLES: &str = "vehicles.ron";
/// Every hex ship in the world (`pbd_core::vehicle::hex_ship::record`,
/// `vehicle-yards` design 6), replaced whole when one is built, changed or
/// comes to rest. A world from before ships has none, which is no ships.
pub const SHIPS: &str = "ships.ron";
/// Every aircraft in the world (`pbd_core::vehicle::aircraft::record`,
/// `vehicle-yards` design 15), replaced whole when one rolls out or
/// changes. A world from before aircraft has none.
pub const AIRCRAFT: &str = "aircraft.ron";
/// Present once the intro cutscene has played in the world (`intro-cutscene`
/// design 23g): it plays on the world's first sleep, once. A world from
/// before it has none, and plays it on its next sleep.
pub const INTRO: &str = "intro.played";
/// Where the slots live, relative to the working directory.
pub const ROOT: &str = crate::paths::DEV_SAVES;
/// The longest a world's name may be, in bytes. Tenebris's `NAME_MAX`, for
/// its reason: a name is drawn in a list and used to make a path, and both
/// have a width past which they stop working.
pub const NAME_MAX: usize = 31;
/// How often the pose is written, seconds. Tenebris's own figure for the same
/// job: pose is the one part of a save that is genuinely cheap to lose, which
/// is exactly why it is the only part on a timer.
pub const AUTOSAVE_S: f32 = 5.0;

pub use pbd_save::water_author;

pub fn now_unix_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A slot, as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// The directory name. Derived from the player's name and never the name
    /// itself, because a name is text and a directory is a path.
    pub id: String,
    pub file: WorldFile,
    /// What the world is, or `None` for a slot made before identities, which
    /// gains one when it is opened.
    pub identity: Option<Identity>,
}

/// A directory name for a player's name: lower case, letters and digits, and a
/// hyphen for anything else.
///
/// It is not reversible and does not need to be: the NAME lives in the world
/// file, and this only has to be a legal, stable, distinct path. A name that
/// leaves nothing behind gets one, so "???" is still a world.
pub fn slot_id(name: &str) -> String {
    let mut id: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .replace("--", "-");
    id.truncate(NAME_MAX);
    if id.is_empty() {
        id = format!("world-{}", now_unix_s());
    }
    id
}

/// Every slot on disk, newest played first.
///
/// Sorted, and the tie broken by the id, because a save list whose order comes
/// from a directory read is a list that reorders itself between launches.
pub fn list(root: &Path) -> Vec<Slot> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut slots: Vec<Slot> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(entry.path().join(WORLD)).ok()?;
            Some(Slot {
                file: WorldFile::from_ron(&text)?,
                identity: read_identity(&entry.path()),
                id,
            })
        })
        .collect();
    slots.sort_by(|a, b| {
        b.file
            .played_unix_s
            .cmp(&a.file.played_unix_s)
            .then_with(|| a.id.cmp(&b.id))
    });
    slots
}

/// Make a slot, writing its world file at once so it is in the list before
/// anything has been played in it. A name already taken gets a suffix rather
/// than opening somebody else's world.
pub fn create(root: &Path, name: &str, seed: u64) -> std::io::Result<Slot> {
    create_in(root, name, seed, pbd_core::survival::WorldMode::Explorer)
}

/// [`create`], a world of `mode` (`survival-mode` design 1: fixed once
/// chosen).
pub fn create_in(
    root: &Path,
    name: &str,
    seed: u64,
    mode: pbd_core::survival::WorldMode,
) -> std::io::Result<Slot> {
    let name = &name[..name.len().min(NAME_MAX)];
    let base = slot_id(name);
    let mut id = base.clone();
    let mut suffix = 2;
    while root.join(&id).exists() {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    let file = WorldFile::new(name.to_string(), seed, now_unix_s());
    // An Explorer world's identity is written as before modes were.
    let identity = if mode.is_survival() {
        Identity::new_in(seed, mode)
    } else {
        Identity::new(seed)
    };
    std::fs::create_dir_all(root.join(&id))?;
    // The identity first and with a barrier, so a slot in the list always
    // says what it is.
    write_identity(&root.join(&id), &identity)?;
    std::fs::write(root.join(&id).join(WORLD), file.to_ron())?;
    Ok(Slot {
        id,
        file,
        identity: Some(identity),
    })
}

/// A slot's identity, where it has one.
pub fn read_identity(directory: &Path) -> Option<Identity> {
    let text = std::fs::read_to_string(directory.join(IDENTITY)).ok()?;
    let identity = Identity::from_ron(&text);
    if identity.is_none() {
        warn!("{}: identity.ron could not be read", directory.display());
    }
    identity
}

fn write_identity(directory: &Path, identity: &Identity) -> std::io::Result<()> {
    writer::replace_durably(&directory.join(IDENTITY), identity.to_ron().as_bytes())
}

/// The generator a slot's world is made by: its identity's, or 4 for a slot
/// from before identities, which is the only version one could have been
/// made under.
pub fn generator_of(slot: &Slot) -> u32 {
    slot.identity
        .as_ref()
        .map_or(4, |identity| identity.generator)
}

/// Why this build will not open a slot, naming the version it lacks, or
/// `None` when it will. A slot with no identity yet predates them, and was
/// made under versions every build since carries.
pub fn refusal(slot: &Slot) -> Option<String> {
    slot.identity.as_ref().and_then(Identity::refusal)
}

/// Remove a slot and everything in it. The caller is responsible for having
/// asked twice: this is the part that cannot be undone.
pub fn delete(root: &Path, id: &str) -> std::io::Result<()> {
    // Never anything but a direct child of the saves root, whatever the caller
    // believes an id is.
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a slot id",
        ));
    }
    std::fs::remove_dir_all(root.join(id))
}

/// What the player was doing, for the snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub heading: Vec3,
    pub pitch: f32,
    pub selected: usize,
}

/// How many of a species were caught, and the longest, cm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatchRecord {
    pub count: u32,
    pub best_cm: u32,
}

impl CatchRecord {
    fn add(&mut self, length_cm: u32) {
        self.count += 1;
        self.best_cm = self.best_cm.max(length_cm);
    }
}

/// What replaying a log gives back.
#[derive(Default)]
struct Replayed {
    edits: Edits,
    carried: Option<Slots>,
    kit: u32,
    catches: BTreeMap<u16, CatchRecord>,
    equipment: Option<Equipment>,
    drops: BTreeMap<u64, ItemDrop>,
    next_drop: u64,
    records: Records,
    yields: YieldSet,
    damaged: usize,
}

/// This world, in memory and on disk.
#[derive(Resource)]
pub struct WorldSave {
    /// Every edit, which the column tier and the LOD rebuild read.
    pub edits: Edits,
    /// The hotbar as the log last recorded it, for the load to restore.
    pub carried: Option<Slots>,
    /// The highest starting-kit version the log says was dealt into this
    /// world's hotbar; nought where none was.
    pub kit: u32,
    /// Where the player was, for the load to put them back.
    pub pose: Option<Pose>,
    /// The world's clock when it was last snapshotted, for the load to resume
    /// the hour and the season.
    pub world_seconds: Option<f64>,
    /// The atmosphere's saved state, for the load to restore.
    pub weather: Option<Vec<u8>>,
    /// The craft as last written, for the load to put back.
    pub vehicles: Option<VehicleFile>,
    /// The ships as last written, for the load to put back.
    pub ships: Option<ShipFile>,
    /// A ships file is on the disk that this build cannot read. It is kept
    /// as it is and never written over: the ships in it are the player's.
    ships_kept: bool,
    /// The aircraft as last written, and whether a file this build cannot
    /// read is kept on the disk (never written over).
    pub aircraft: Option<AircraftFile>,
    aircraft_kept: bool,
    /// Whether the intro cutscene has played in this world ([`INTRO`]).
    intro_played: bool,
    /// The field guide's record, by species: folded from the log's catch
    /// lines, so there is no second store to keep in step with them.
    pub catches: BTreeMap<u16, CatchRecord>,
    /// The tool slot as the log last recorded it; `None` in a world that
    /// never changed tool, which opens with the new world's kit.
    pub equipment: Option<Equipment>,
    /// The drops the log says are still floating, in the order they were
    /// made, for the load to put back. Their time is judged by the world's
    /// clock once it is running, so one past its life is simply not shown.
    pub drops: Vec<ItemDrop>,
    /// The drops floating now, by id, kept by the lines that make and change
    /// them (a dig's drop, a toss, a pickup): what the in-process server
    /// reads a pickup against (`multiplayer` design 19). Expiry is the app's
    /// (`drops.rs`): an expired drop is never asked about.
    live_drops: BTreeMap<u64, ItemDrop>,
    /// What this world is: its seed and the versions that make it.
    pub identity: Identity,
    /// Every record the log holds, by kind and id: its last value
    /// (`world-persistence` decision 11). Kinds this build does not know are
    /// held as their text.
    pub records: Records,
    /// What the player has touched, which a world process may not change
    /// (decision 6).
    pub yields: YieldSet,
    /// The id the next drop is given: one past the highest the log names.
    next_drop: u64,
    /// Each region's last sequence and digest (`multiplayer` design 4):
    /// every edit the writers below take is numbered in its region.
    ledger: Ledger,
    /// Single player's server, in process (`multiplayer` design 18): every
    /// player edit is decided by it, with this save as its store. Made on
    /// first use, from the world's generator and the worms it is set to.
    local: Option<pbd_server::Server>,
    /// On a game that joined another's world: the requests for that server,
    /// sent each frame (design 20). `None` when this game is the authority.
    outgoing: Option<Outgoing>,
    /// The worms the server's columns are carved by: the tier's own
    /// (`ColumnSettings::worms`), set by the app.
    worms: pbd_core::worms::WormField,
    slot: Option<Slot>,
    root: PathBuf,
    writer: SaveWriter,
    /// Which opening of a world this is, unique for the run: what a system
    /// that keeps state per world (`missions`) compares to see that a load
    /// replaced the save.
    serial: u64,
}

/// A `glow-plant` record (`glowing-mushrooms` design 4) into the picks the
/// column build reads; any other record is left alone.
fn fold_glow_pick(edits: &mut Edits, record: &StoredRecord) {
    if record.kind != pbd_core::flora::GLOW_PLANT_RECORD {
        return;
    }
    if let Some(picked) = record.read::<pbd_core::flora::GlowPicked>() {
        edits.glow.pick(record.id as u32, picked.day);
    }
}

/// The next [`WorldSave::serial`].
fn next_serial() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A joined game's requests: queued for the next send, and sent and waiting
/// for the server's answer, oldest first (design 20).
#[derive(Clone, Debug, Default)]
struct Outgoing {
    queued: Vec<pbd_core::net::protocol::Request>,
    waiting: Vec<pbd_core::net::protocol::Request>,
    /// The player's own slots, as the server last sent them and the hotbar
    /// has not yet taken (design 22).
    slots: Option<Slots>,
    /// Drops made and picked, as the server told it, not yet applied to
    /// the live drops (design 23).
    drop_news: Vec<pbd_core::net::protocol::ToClient>,
    /// The server's last sequence of each region this game applied
    /// (design 29): not this game's own ledger's count.
    server_seq: BTreeMap<u32, u64>,
    /// Regions to ask for whole, and those asked for and not yet sent.
    resync: Vec<u32>,
    resync_waiting: std::collections::BTreeSet<u32>,
    /// Each region's last sequence at which its digest matched the
    /// server's (`edit-deltas`): what a resync asks to be caught up from.
    agreed: BTreeMap<u32, u64>,
    /// Regions caught up by a delta since they last matched: asked again,
    /// they are asked for whole, so a delta that did not mend a region is
    /// never asked for twice.
    delta_tried: std::collections::BTreeSet<u32>,
    /// The world clock the server last sent, s (design 15.8), not yet taken.
    clock_s: Option<f64>,
    /// Each power network's share as the server last sent it
    /// (`early-power` design 13.9): a joined game draws its lamps from
    /// these and never computes one.
    power: pbd_core::power::Shares,
    /// A track or train record came from the server since the railway last
    /// read them (`land-transport` design 33).
    rail_changed: bool,
    /// Where the server last said each moving train is, not yet taken: the
    /// train, its track, its place and its speed.
    trains: Vec<(u64, u64, f64, f32)>,
}

/// The save as the in-process server's store (`multiplayer` design 18):
/// its edits and ledger, and its writer for the journal, writing the line
/// [`WorldSave::accept`] writes, the drop the app made included.
struct SaveStore<'a> {
    save: &'a mut WorldSave,
    /// The drop the next commit writes: the app's, made before it asked, or
    /// one made here for a remote player's dig (design 23).
    drop: Option<ItemDrop>,
}

impl SaveStore<'_> {
    /// The slots a line carries for `author`'s deed. A line has no author
    /// token: every player line is player 0's, the host's (`world-persistence`
    /// decision 11). So a guest's deed is written with the host's own slots
    /// as they stand, never the guest's (`multiplayer` design 22).
    fn own(&self, author: &Author, carried: &Slots) -> Slots {
        if *author == Author::Player(0) {
            carried.clone()
        } else {
            self.save.carried.clone().unwrap_or_default()
        }
    }
}

impl pbd_server::Store for SaveStore<'_> {
    fn edits(&self) -> &Edits {
        &self.save.edits
    }
    fn ledger(&self) -> &Ledger {
        &self.save.ledger
    }
    fn commit(&mut self, author: &Author, edit: Edit, carried: &Slots) -> Option<Sequenced> {
        let own = self.own(author, carried);
        let drop = self.drop.take();
        self.save.accept_sequenced(edit, drop.as_ref(), &own)
    }
    fn commit_world(&mut self, author: &Author, edit: Edit) -> Option<Sequenced> {
        self.save.accept_world_edit(author, edit)
    }
    fn floating(
        &mut self,
        author: &Author,
        item: pbd_core::inventory::Item,
        cell: u32,
        layer: u16,
        made_s: f64,
    ) -> Option<ItemDrop> {
        if *author == Author::Player(0) {
            // The host's own dig: the app made its drop before it asked, and
            // single player's lines stay what they were.
            return self.drop;
        }
        // A remote player's: the drop `Drops::make` makes for a dig, at the
        // cell half a metre up, in the body's frame (`world-frames` 10.4).
        let direction = pbd_core::cell_key::key_direction(cell)?
            .as_dvec3()
            .normalize();
        let centre = direction
            * (f64::from(crate::planet::planet_radius())
                + f64::from(pbd_core::column::layer_altitude(usize::from(layer)))
                + 0.5);
        let id = self.save.next_drop_id();
        let drop = ItemDrop {
            id,
            item,
            count: 1,
            position: pbd_core::drops::scattered(centre, id),
            made_s,
        };
        self.drop = Some(drop);
        Some(drop)
    }
    fn commit_pack(&mut self, author: &Author, carried: &Slots) -> bool {
        if *author != Author::Player(0) {
            // Only the guest's own slots changed: the server holds them, and
            // the save keeps nothing of a guest's until its player record.
            return true;
        }
        self.save.record_pack(carried)
    }
    fn drop(&self, id: u64) -> Option<ItemDrop> {
        self.save.live_drops.get(&id).copied()
    }
    fn commit_pick(&mut self, author: &Author, id: u64, left: u16, carried: &Slots) -> bool {
        let own = self.own(author, carried);
        self.save.record_pick(id, left, &own)
    }
    fn commit_record(&mut self, author: &Author, record: StoredRecord) -> bool {
        self.save.store(author, vec![record]).is_some()
    }
    fn record(&self, kind: &str, id: u64) -> Option<StoredRecord> {
        self.save.records.get(kind, id).cloned()
    }
    fn records_of(&self, kind: &str) -> Vec<StoredRecord> {
        self.save.records.of_kind(kind).cloned().collect()
    }
    fn commit_record_with_hands(
        &mut self,
        author: &Author,
        record: StoredRecord,
        carried: &Slots,
    ) -> bool {
        let own = self.own(author, carried);
        let schema = record.schema;
        self.save.store_with_hands(record, schema, &own)
    }
    fn commit_toss(
        &mut self,
        author: &Author,
        stack: pbd_core::inventory::Stack,
        at: bevy::math::DVec3,
        made_s: f64,
        carried: &Slots,
    ) -> Option<ItemDrop> {
        let id = self.save.next_drop_id();
        // Pushed aside by its id, as `Drops::make` always placed a toss.
        let drop = ItemDrop {
            id,
            item: stack.item,
            count: stack.count,
            position: pbd_core::drops::scattered(at, id),
            made_s,
        };
        let own = self.own(author, carried);
        self.save.record_toss(&drop, &own).then_some(drop)
    }
}

impl Default for WorldSave {
    fn default() -> Self {
        Self {
            edits: Edits::new(),
            ledger: Ledger::default(),
            local: None,
            outgoing: None,
            worms: pbd_core::worms::WormField::DEFAULT,
            carried: None,
            kit: 0,
            pose: None,
            world_seconds: None,
            weather: None,
            vehicles: None,
            ships: None,
            ships_kept: false,
            aircraft: None,
            aircraft_kept: false,
            intro_played: false,
            catches: BTreeMap::new(),
            equipment: None,
            drops: Vec::new(),
            live_drops: BTreeMap::new(),
            records: Records::new(),
            yields: YieldSet::new(),
            // The seed is every generator version's (only the moisture moves), and
            // reading it here must not fix this run's generator before the
            // launch has chosen it from the world it opens.
            identity: Identity::new(pbd_core::planet_gen::TerrainConfig::TENEBRIS.seed),
            next_drop: 0,
            slot: None,
            root: crate::paths::saves_dir(),
            writer: SaveWriter::none(),
            serial: next_serial(),
        }
    }
}

impl WorldSave {
    /// Open a slot: replay its log, read its pose, and start the writer on it.
    pub fn open(root: PathBuf, slot: Slot) -> Self {
        let directory = root.join(&slot.id);
        let identity = ensure_identity(&directory, &slot);
        let mut writer = SaveWriter::new(&directory);
        let text = log_text(&directory, &slot, &mut writer);
        // The key migration is the one deliberate upgrade there is: a log it
        // moved to exact keys is recorded as keyed so, once it has.
        let identity = if identity.keys < KEY_VERSION && directory.join(LOG).exists() {
            let upgraded = Identity {
                keys: KEY_VERSION,
                ..identity
            };
            if let Err(error) = write_identity(&directory, &upgraded) {
                error!("'{}': identity not upgraded: {error}", slot.id);
            }
            upgraded
        } else {
            identity
        };
        let Replayed {
            edits,
            carried,
            kit,
            catches,
            equipment,
            drops,
            next_drop,
            records,
            yields,
            damaged,
        } = replay(&text);
        if damaged > 0 {
            warn!("{damaged} damaged lines skipped in {}", slot.id);
        }
        // The glowing mushrooms picked, which the column build reads beside
        // the edits (`glowing-mushrooms` design 4).
        let mut edits = edits;
        for record in records.of_kind(pbd_core::flora::GLOW_PLANT_RECORD) {
            fold_glow_pick(&mut edits, record);
        }
        info!(
            "world '{}' loaded: {} edits across {} cells",
            slot.file.name,
            edits.len(),
            edits.cells()
        );
        let pose = slot.file.position.map(|position| Pose {
            position: Vec3::from(position),
            heading: slot.file.heading.map_or(Vec3::X, Vec3::from),
            pitch: slot.file.pitch,
            selected: slot.file.selected,
        });
        let world_seconds = slot.file.world_seconds.filter(|s| s.is_finite());
        let weather = std::fs::read(directory.join(WEATHER)).ok();
        let vehicles = read_vehicles(&directory.join(VEHICLES));
        let (ships, ships_kept) = read_ships(&directory.join(SHIPS));
        let (aircraft, aircraft_kept) = read_aircraft(&directory.join(AIRCRAFT));
        let intro_played = directory.join(INTRO).exists();
        Self {
            ledger: Ledger::of(&edits),
            local: None,
            outgoing: None,
            worms: pbd_core::worms::WormField::DEFAULT,
            edits,
            carried,
            kit,
            pose,
            world_seconds,
            weather,
            vehicles,
            ships,
            ships_kept,
            aircraft,
            aircraft_kept,
            intro_played,
            catches,
            equipment,
            live_drops: drops.iter().map(|(&id, &drop)| (id, drop)).collect(),
            drops: drops.into_values().collect(),
            identity,
            records,
            yields,
            next_drop,
            slot: Some(slot),
            writer,
            root,
            serial: next_serial(),
        }
    }

    /// The world with no disk behind it: a capture, a test, a smoke run.
    /// Everything works and nothing is written, which is why the call sites
    /// need no branch.
    pub fn memory_only() -> Self {
        Self::default()
    }

    /// The world's seed, from its identity.
    pub fn seed(&self) -> u64 {
        self.identity.seed
    }

    /// Which opening of a world this is: unique for the run.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    pub fn slot(&self) -> Option<&Slot> {
        self.slot.as_ref()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// How many records are queued and not yet on disk, and what has gone
    /// wrong if anything has.
    pub fn pending(&self) -> u64 {
        self.writer.pending()
    }

    pub fn failure(&self) -> Option<String> {
        self.writer.failure()
    }

    /// Accept one edit: apply it and queue the record. Nothing here opens,
    /// writes, flushes or syncs - the frame does not wait for a disk.
    ///
    /// It refuses once the writer has REPORTED a failure, and that is the
    /// durability rule's teeth in an async writer: the first failed write is
    /// the last accepted edit, so the world in front of the player cannot go
    /// on drifting away from the world on disk.
    ///
    /// A dig's line carries the drop it made (`inventory-grid` decision 4),
    /// so the hole and the block floating beside it reach the disk together.
    pub fn accept(&mut self, edit: Edit, drop: Option<&ItemDrop>, carried: &Slots) -> bool {
        self.accept_sequenced(edit, drop, carried).is_some()
    }

    /// [`WorldSave::accept`], answering with the edit's place in its
    /// region's order: what APPLY takes (`edit-pipeline` 5), and what a
    /// server sends its subscribers.
    pub fn accept_sequenced(
        &mut self,
        edit: Edit,
        drop: Option<&ItemDrop>,
        carried: &Slots,
    ) -> Option<Sequenced> {
        if self.writer.failure().is_some() {
            return None;
        }
        self.edits.set(edit);
        let sequenced = Some(self.ledger.accept(edit, &self.edits));
        // The player's: no world process may change this cell again.
        self.yields.touch_cell(edit.cell);
        if let Some(drop) = drop {
            self.next_drop = self.next_drop.max(drop.id + 1);
            self.live_drops.insert(drop.id, *drop);
        }
        self.writer.append(format::line_of(edit, drop, carried));
        sequenced
    }

    /// Decide a player's edit on the in-process server and, if it takes it,
    /// journal it exactly as [`WorldSave::accept`] does (`multiplayer` 4.2,
    /// design 18): the server decides with the core rule over a column it
    /// generates from the seed, the worms and these edits, then this save
    /// takes it as the server's store. `carried` is the player's slots as
    /// they stand and `hands` what the app settled; `drop` is the drop the
    /// app made for what the edit floats out.
    pub fn decide_edit(
        &mut self,
        edit: Edit,
        hands: pbd_core::accept::Hands,
        carried: &Slots,
        drop: Option<&ItemDrop>,
    ) -> Result<pbd_server::Decided, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, drop, |server, store| {
            server.edit(store, 0, 0, edit, hands, carried.clone())
        })
    }

    /// Decide a move in the pack on the in-process server and journal the
    /// slots after it (`multiplayer` design 19): the `pack` line
    /// [`WorldSave::record_pack`] writes.
    pub fn decide_pack(
        &mut self,
        mv: pbd_core::accept::PackMove,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.pack(store, 0, 0, mv, carried.clone())
        })
    }

    /// Decide a pickup of drop `id` on the in-process server (`multiplayer`
    /// design 19): the slots after it and what is left on the drop, with the
    /// `pick` line [`WorldSave::record_pick`] writes.
    pub fn decide_pick(
        &mut self,
        id: u64,
        carried: &Slots,
    ) -> Result<(Slots, u16), pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.pick(store, 0, 0, id, carried.clone())
        })
    }

    /// Decide this game's own toss through the server (`multiplayer` design
    /// 25): `count` of slot `slot`, to land at `at`, made at `made_s` (the
    /// app's clock, so the line is the one `record_toss` always wrote).
    pub fn decide_toss(
        &mut self,
        slot: usize,
        count: u16,
        at: bevy::math::DVec3,
        made_s: f64,
        carried: &Slots,
    ) -> Result<(Slots, ItemDrop), pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.toss(store, 0, 0, (slot, count), at, made_s, carried.clone())
        })
    }

    /// Decide this game's own sowing through the server (`multiplayer`
    /// design 26): the seed in `slot` on the tilled soil at `cell`'s
    /// `layer`, at `now_s`. The slots after, or why not.
    pub fn decide_plant(
        &mut self,
        at: (u32, u16, usize),
        now_s: f64,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.plant(store, 0, 0, at, now_s, carried.clone())
        })
    }

    /// Decide this game's own sapling planting through the server
    /// (`tree-saplings` design 3): the sapling in `slot` on `cell`'s
    /// `layer`, where its tree was felled. The slots after, or why not.
    pub fn decide_plant_sapling(
        &mut self,
        at: (u32, u16, usize),
        axe_logs: u16,
        now_s: f64,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.plant_sapling(store, 0, 0, at, axe_logs, now_s, carried.clone())
        })
    }

    /// Decide this game's own planting of a propagule through the server
    /// (`regrow-everything` design 7): what slot `at.2` holds on `cell`'s
    /// `layer`. `tree_stands` is whether the cell's generated tree stands.
    /// The slots after, or why not.
    pub fn decide_plant_propagule(
        &mut self,
        at: (u32, u16, usize),
        tree_stands: bool,
        axe_logs: u16,
        now_s: f64,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.plant_propagule(
                store,
                0,
                0,
                at,
                tree_stands,
                axe_logs,
                now_s,
                carried.clone(),
            )
        })
    }

    /// A cell's planted plant, read.
    pub fn planted(&self, cell: u32) -> Option<pbd_core::regrow::Planted> {
        self.records
            .get(pbd_core::regrow::PLANT_KIND, u64::from(cell))?
            .read()
    }

    /// The world grows the saplings due at `now_s` into their trees
    /// (`tree-saplings` design 4): for each, the cell's `tree` record back
    /// to no logs taken and the sapling marked grown, in one store named
    /// for the `sapling` process. How many grew.
    pub fn grow_saplings(
        &mut self,
        settings: &pbd_core::saplings::SaplingSettings,
        now_s: f64,
    ) -> usize {
        use pbd_core::gather::{TREE_KIND, TREE_SCHEMA};
        use pbd_core::saplings::{GROW_PROCESS, SAPLING_KIND, SAPLING_SCHEMA, Sapling};
        let due: Vec<(u64, Sapling)> = self
            .records
            .of_kind(SAPLING_KIND)
            .filter_map(|r| r.read::<Sapling>().map(|s| (r.id, s)))
            .filter(|(_, s)| s.due(settings, now_s))
            .collect();
        let mut grew = 0;
        for (id, sapling) in due {
            let author = Author::World {
                process: GROW_PROCESS.to_string(),
                kind: SAPLING_KIND.to_string(),
                id,
            };
            let records = vec![
                StoredRecord::of(
                    TREE_KIND,
                    id,
                    TREE_SCHEMA,
                    &pbd_core::saplings::standing_tree(),
                ),
                StoredRecord::of(
                    SAPLING_KIND,
                    id,
                    SAPLING_SCHEMA,
                    &Sapling {
                        grown: true,
                        ..sapling
                    },
                ),
            ];
            if self.store(&author, records).is_none() {
                break;
            }
            grew += 1;
        }
        grew
    }

    /// Decide this game's own harvest of `cell` through the server, with
    /// `farm`'s tuning (design 26).
    pub fn decide_harvest(
        &mut self,
        cell: u32,
        now_s: f64,
        farm: &pbd_core::farming::FarmSettings,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        self.with_server(carried, None, |server, store| {
            server.set_farm(farm.clone());
            server.harvest(store, 0, 0, cell, now_s, carried.clone())
        })
    }

    /// Decide this game's own watering of `cell` from the bucket in hand
    /// through the server, the same rule a joined player's
    /// `Request::Water` is decided by (`crop-water` design 6).
    pub fn decide_water(
        &mut self,
        cell: u32,
        now_s: f64,
        farm: &pbd_core::farming::FarmSettings,
        carried: &Slots,
    ) -> Result<Slots, pbd_core::net::protocol::Refusal> {
        let watered = self.with_server(carried, None, |server, store| {
            server.set_farm(farm.clone());
            server.water(store, 0, 0, cell, now_s, carried.clone())
        });
        if watered.is_ok() {
            use pbd_core::farming::water::{BUCKET_KIND, BUCKET_SCHEMA, CAN_KIND, CAN_SCHEMA};
            self.note_record_kinds(&[(BUCKET_KIND, BUCKET_SCHEMA), (CAN_KIND, CAN_SCHEMA)]);
        }
        watered
    }

    /// The world time this world took up the water rule, from its
    /// `crop_water` record (`crop-water` design 7); `None` before.
    pub fn crop_water_since(&self) -> Option<f64> {
        use pbd_core::farming::water::{CROP_WATER_ID, CROP_WATER_KIND, Since};
        self.records
            .get(CROP_WATER_KIND, CROP_WATER_ID)?
            .read::<Since>()
            .map(|s| s.since_s)
    }

    /// The first time a world opens under the water rule: its one
    /// `crop_water` line, written as the world's creation at `now_s`
    /// (design 7). Nothing is written per plot. A joined game leaves it to
    /// the host. The record's time.
    pub fn open_crop_water(&mut self, now_s: f64) -> Option<f64> {
        use pbd_core::farming::water::{CROP_WATER_ID, CROP_WATER_KIND, CROP_WATER_SCHEMA, Since};
        if let Some(since) = self.crop_water_since() {
            return Some(since);
        }
        if self.joined() {
            return None;
        }
        let record = StoredRecord::of(
            CROP_WATER_KIND,
            CROP_WATER_ID,
            CROP_WATER_SCHEMA,
            &Since { since_s: now_s },
        );
        self.store(&Author::Creation, vec![record])?;
        self.note_record_kinds(&[(CROP_WATER_KIND, CROP_WATER_SCHEMA)]);
        Some(now_s)
    }

    /// The `crop-water` world process's step at `now_s` (design 6): for
    /// each plot `rain_of` says is in the loaded area, the rain on it over
    /// the last `hours` game hours (0..1, `None` where it is not loaded or
    /// not open to the sky), and any wither found, written as the world's,
    /// one line a plot it changed (`@wcropwater:plot/<cell>`). Drying and
    /// growth are derived and never written. The plots it changed.
    pub fn step_crop_water(
        &mut self,
        farm: &pbd_core::farming::FarmSettings,
        now_s: f64,
        hours: f32,
        mut place_of: impl FnMut(u32, u16) -> Option<(pbd_core::farming::Soil, f32)>,
    ) -> usize {
        use pbd_core::farming::{PLOT_KIND, PLOT_SCHEMA, Plot};
        let changed: Vec<(u64, Plot)> = self
            .records
            .of_kind(PLOT_KIND)
            .filter_map(|r| Some((r.id, r.read::<Plot>()?)))
            .filter(|(_, p)| p.crop().is_some())
            .filter_map(|(id, plot)| {
                let (soil, rain) = place_of(id as u32, plot.layer)?;
                let adds = farm.water.rain_adds(rain, hours);
                let after = if adds > 0.0 {
                    plot.watered(farm, soil, adds, now_s)
                } else {
                    plot.wither_found(farm, soil, now_s)
                }?;
                (after != plot).then_some((id, after))
            })
            .collect();
        let mut wrote = 0;
        for (id, plot) in changed {
            let author = Author::World {
                process: pbd_core::farming::water::PROCESS.to_string(),
                kind: PLOT_KIND.to_string(),
                id,
            };
            let record = StoredRecord::of(PLOT_KIND, id, PLOT_SCHEMA, &plot);
            if self.store(&author, vec![record]).is_none() {
                break;
            }
            wrote += 1;
        }
        wrote
    }

    /// A world record the server sent this joined game (design 26): held as
    /// the host holds it, written nowhere.
    pub fn take_remote_record(&mut self, record: StoredRecord) {
        use pbd_core::rail::{track::TRACK_KIND, train::TRAIN_KIND};
        if (record.kind == TRACK_KIND || record.kind == TRAIN_KIND)
            && let Some(out) = self.outgoing.as_mut()
        {
            out.rail_changed = true;
        }
        fold_glow_pick(&mut self.edits, &record);
        let before = self.records.put(record.clone());
        self.yields.touch_record(before.as_ref(), &record);
    }

    /// Run `decide` on single player's server with this save as its store.
    fn with_server<T>(
        &mut self,
        carried: &Slots,
        drop: Option<&ItemDrop>,
        decide: impl FnOnce(&mut pbd_server::Server, &mut SaveStore) -> T,
    ) -> T {
        let mut server = self
            .local
            .take()
            .unwrap_or_else(|| self.local_server(carried));
        let decided = {
            let mut store = SaveStore {
                save: self,
                drop: drop.copied(),
            };
            decide(&mut server, &mut store)
        };
        self.local = Some(server);
        decided
    }

    /// Everything the in-process server has to send (design 20): a hosted
    /// world's network sends it each frame; single player drops it, having
    /// nobody to send to.
    pub fn take_outbox(&mut self) -> Vec<(pbd_server::To, pbd_core::net::protocol::ToClient)> {
        self.local.as_mut().map(|s| s.drain()).unwrap_or_default()
    }

    /// Whether the in-process server has anything to send.
    pub fn has_outbox(&self) -> bool {
        self.local.as_ref().is_some_and(|s| s.has_outbox())
    }

    /// A remote player's first message, on a hosted world (design 20): joined
    /// with `slots` if new, and sent every region with an edit, nearest to
    /// `near` first. Returns their number, or `None` with the refusal queued.
    pub fn serve_join(
        &mut self,
        connection: u64,
        hello: &pbd_core::net::protocol::ToServer,
        slots: &Slots,
        near: Option<bevy::math::Vec3>,
    ) -> Option<u32> {
        self.with_server(slots, None, |server, store| {
            let player = server.join(connection, hello, slots.clone())?;
            server.snapshot_all(&*store, player, near);
            Some(player)
        })
    }

    /// A remote player's message, on a hosted world: decided against this
    /// save (design 20). The answers are in [`WorldSave::take_outbox`].
    pub fn serve(&mut self, player: u32, message: pbd_core::net::protocol::ToServer) {
        let carried = self.carried.clone().unwrap_or_default();
        self.with_server(&carried, None, |server, store| {
            server.handle(store, player, message)
        });
    }

    /// The host's own player's look (`player-character` 4.3), for the
    /// players who joined.
    pub fn serve_look(&mut self, look: pbd_core::townsfolk::look::Look) {
        if let Some(server) = self.local.as_mut() {
            server.look(0, look);
        }
    }

    /// The host's own chat line (`multiplayer` design 31), through the
    /// server like anyone's. `false` if the server is not made yet (nothing
    /// has been asked of it), so nobody else is on to hear it.
    pub fn serve_chat(&mut self, text: &str) -> bool {
        match self.local.as_mut() {
            Some(server) => {
                server.chat(0, text);
                true
            }
            None => false,
        }
    }

    /// The host's own player's pose (`multiplayer` design 24), for the
    /// players who joined: nothing until someone has joined.
    pub fn serve_presence(&mut self, pose: pbd_core::net::protocol::Pose) {
        if let Some(server) = self.local.as_mut() {
            server.presence(0, pose);
        }
    }

    /// A remote player left.
    pub fn serve_leave(&mut self, player: u32) {
        if let Some(server) = self.local.as_mut() {
            server.leave(player);
        }
    }

    /// Changes the server sent this joined game (design 20): set in its copy
    /// of the edits and numbered, written nowhere (the world's save is the
    /// host's).
    pub fn take_remote(&mut self, edits: &[Edit]) {
        for &edit in edits {
            self.edits.set(edit);
            self.ledger.accept(edit, &self.edits);
        }
    }

    /// Whether this game joined another's world (design 20): its edits are
    /// requests to that server, not decided here.
    pub fn joined(&self) -> bool {
        self.outgoing.is_some()
    }

    /// Mark this game as joined to a remote world.
    pub fn join_remote(&mut self) {
        self.outgoing = Some(Outgoing::default());
    }

    /// Queue a request for the remote server, once: a request already queued
    /// or waiting for its answer is not sent again (a held button asks every
    /// frame until the server's change comes back).
    pub fn send_request(&mut self, request: pbd_core::net::protocol::Request) -> bool {
        let Some(out) = self.outgoing.as_mut() else {
            return false;
        };
        if out.queued.contains(&request) || out.waiting.contains(&request) {
            return false;
        }
        out.queued.push(request);
        true
    }

    /// The requests queued for the remote server, now waiting for answers.
    pub fn take_requests(&mut self) -> Vec<pbd_core::net::protocol::Request> {
        let Some(out) = self.outgoing.as_mut() else {
            return Vec::new();
        };
        let sent = std::mem::take(&mut out.queued);
        out.waiting.extend(sent.iter().copied());
        sent
    }

    /// The player's own slots, sent by the server (design 22), for the
    /// hotbar to take.
    pub fn take_remote_slots(&mut self, slots: Slots) {
        if let Some(out) = self.outgoing.as_mut() {
            out.slots = Some(slots);
        }
    }

    /// A change the server sent, `seq` in `region` (design 29): its edit set
    /// in this game's copy, and the server's sequence kept.
    pub fn take_change(&mut self, region: u32, seq: u64, edit: Edit) {
        self.take_remote(&[edit]);
        if let Some(out) = self.outgoing.as_mut() {
            out.server_seq.insert(region, seq);
        }
    }

    /// A region whole from the server, as of `seq` (design 29): every cell
    /// of it this game holds is cleared, the snapshot's edits set, and the
    /// region's digest and sequence made the server's. Returns the edits the
    /// tier must be brought round to: the snapshot's, and each cleared layer
    /// the snapshot does not name back to what the seed made it.
    pub fn take_snapshot(&mut self, region: u32, seq: u64, edits: &[Edit]) -> Vec<Edit> {
        self.replace_cells(region, seq, edits, None)
    }

    /// The cells of a region changed since `since`, whole, as of `seq`
    /// (`edit-deltas`): each named cell this game holds is cleared and set
    /// to the delta's; the rest of the region is left. Returns the edits for
    /// the tier, as [`WorldSave::take_snapshot`] does.
    pub fn take_delta(&mut self, region: u32, seq: u64, edits: &[Edit]) -> Vec<Edit> {
        let mut keys: Vec<u32> = edits.iter().map(|e| e.cell).collect();
        keys.dedup();
        self.replace_cells(region, seq, edits, Some(&keys))
    }

    /// Replace `region`'s cells (all of them, or only `only`) with `edits`.
    fn replace_cells(
        &mut self,
        region: u32,
        seq: u64,
        edits: &[Edit],
        only: Option<&[u32]>,
    ) -> Vec<Edit> {
        let in_region = |cell: u32| {
            pbd_core::cell_key::region::of_key(cell) == Some(region)
                && only.is_none_or(|keys| keys.contains(&cell))
        };
        let mut cleared: Vec<Edit> = self
            .edits
            .all()
            .into_iter()
            .filter(|e| in_region(e.cell))
            .collect();
        let mut cells: Vec<u32> = cleared.iter().map(|e| e.cell).collect();
        cells.dedup();
        for &cell in &cells {
            self.edits.clear_cell(cell);
        }
        for &edit in edits {
            self.edits.set(edit);
        }
        let mut keys: Vec<u32> = edits.iter().map(|e| e.cell).collect();
        keys.dedup();
        if only.is_some() {
            self.ledger.patch(region, seq, &keys, &self.edits);
        } else {
            self.ledger.resync(region, seq, &keys, &self.edits);
        }
        // A cleared layer the snapshot does not name goes back to the seed's.
        cleared.retain(|c| !edits.iter().any(|e| e.cell == c.cell && e.layer == c.layer));
        let terrain = crate::planet::terrain_config();
        let mut out: Vec<Edit> = edits.to_vec();
        for gone in cleared {
            let Some(direction) = pbd_core::cell_key::key_direction(gone.cell) else {
                continue;
            };
            let near = pbd_core::worms::gather(&self.worms, terrain, direction, 0.0);
            let column = pbd_core::column::generate_edited(
                &near,
                &self.worms,
                terrain,
                direction,
                self.edits.for_cell(gone.cell),
            );
            out.push(Edit {
                material: column.material(usize::from(gone.layer)),
                ..gone
            });
        }
        if let Some(out_) = self.outgoing.as_mut() {
            out_.server_seq.insert(region, seq);
            out_.resync_waiting.remove(&region);
        }
        out
    }

    /// A region's digest from the server, as of its `seq` (design 29): when
    /// this game has reached that sequence and its own digest differs, the
    /// region is asked for whole, once.
    pub fn hear_digest(&mut self, region: u32, seq: u64, digest: u64) {
        let mine = self.ledger.digest(region);
        let Some(out) = self.outgoing.as_mut() else {
            return;
        };
        let reached = out.server_seq.get(&region).copied().unwrap_or(0) == seq;
        if reached && mine == digest {
            out.agreed.insert(region, seq);
            out.delta_tried.remove(&region);
        }
        if reached
            && mine != digest
            && !out.resync_waiting.contains(&region)
            && !out.resync.contains(&region)
        {
            out.resync.push(region);
        }
    }

    /// The regions to ask for, now waiting for their answers, each with the
    /// sequence to be caught up from (`edit-deltas`): the last one it agreed
    /// with the server at, unless a delta was already tried since, or there
    /// is none (then `None`: the region whole).
    pub fn take_resyncs(&mut self) -> Vec<(u32, Option<u64>)> {
        let Some(out) = self.outgoing.as_mut() else {
            return Vec::new();
        };
        let asked = std::mem::take(&mut out.resync);
        out.resync_waiting.extend(asked.iter().copied());
        asked
            .into_iter()
            .map(|region| {
                let since = out
                    .agreed
                    .get(&region)
                    .copied()
                    .filter(|_| !out.delta_tried.contains(&region));
                if since.is_some() {
                    out.delta_tried.insert(region);
                }
                (region, since)
            })
            .collect()
    }

    /// The world clock the server sent (design 15.8).
    pub fn take_remote_clock(&mut self, clock_s: f64) {
        if let Some(out) = self.outgoing.as_mut() {
            out.clock_s = Some(clock_s);
        }
    }

    /// The server's clock, once, for the sky to follow.
    pub fn remote_clock(&mut self) -> Option<f64> {
        self.outgoing.as_mut().and_then(|out| out.clock_s.take())
    }

    /// A power network's share the server sent (`early-power` design 13.9).
    pub fn take_remote_power(&mut self, network: u64, share: u8) {
        if let Some(out) = self.outgoing.as_mut() {
            out.power.insert(network, share);
        }
    }

    /// The shares the server sent, on a joined game; none otherwise.
    pub fn remote_power(&self) -> &pbd_core::power::Shares {
        static NONE: pbd_core::power::Shares = pbd_core::power::Shares::new();
        self.outgoing.as_ref().map_or(&NONE, |out| &out.power)
    }

    /// Where the server said a train is (`land-transport` design 33).
    pub fn take_remote_train(&mut self, train: u64, track: u64, u: f64, speed: f32) {
        if let Some(out) = self.outgoing.as_mut() {
            out.trains.push((train, track, u, speed));
        }
    }

    /// The railway's news on a joined game, taken once: whether a track or
    /// train record came, and where the server said each moving train is,
    /// oldest first.
    pub fn rail_news(&mut self) -> (bool, Vec<(u64, u64, f64, f32)>) {
        self.outgoing.as_mut().map_or((false, Vec::new()), |out| {
            (
                std::mem::take(&mut out.rail_changed),
                std::mem::take(&mut out.trains),
            )
        })
    }

    /// The host's track and train records that changed, to everyone joined
    /// (`land-transport` design 33). A joined game sends nothing. Returns
    /// how many went.
    pub fn serve_rail(&mut self) -> usize {
        // With no server made yet there is nobody to tell: a player who
        // joins later is sent them all.
        if self.joined() || self.local.is_none() {
            return 0;
        }
        let carried = self.carried.clone().unwrap_or_default();
        self.with_server(&carried, None, |server, store| server.publish_rail(&*store))
    }

    /// Where the host's train is and how fast, to everyone joined
    /// (`land-transport` design 33). With no server made yet there is
    /// nobody to tell.
    pub fn serve_train(&mut self, train: u64, track: u64, u: f64, speed: f32) {
        if self.outgoing.is_some() {
            return;
        }
        if let Some(server) = self.local.as_mut() {
            server.publish_train(train, track, u, speed);
        }
    }

    /// The host's power tick decided these shares (`early-power` design
    /// 13.9): the in-process server publishes each change to everyone
    /// joined. With no server made yet there is nobody to tell, and the
    /// next tick after one is made sends them all.
    pub fn serve_power(&mut self, shares: &pbd_core::power::Shares) {
        if let Some(server) = self.local.as_mut() {
            server.publish_power(shares);
        }
    }

    /// The host's next digest, to everyone joined (design 29).
    pub fn serve_digest(&mut self) {
        let carried = self.carried.clone().unwrap_or_default();
        self.with_server(&carried, None, |server, store| {
            server.send_digest(&*store);
        });
    }

    /// News of a drop from the server (design 23), for the live drops.
    pub fn take_drop_news(&mut self, news: pbd_core::net::protocol::ToClient) {
        if let Some(out) = self.outgoing.as_mut() {
            out.drop_news.push(news);
        }
    }

    /// The drop news the server sent since last asked.
    pub fn drop_news(&mut self) -> Vec<pbd_core::net::protocol::ToClient> {
        self.outgoing
            .as_mut()
            .map(|out| std::mem::take(&mut out.drop_news))
            .unwrap_or_default()
    }

    /// The slots the server sent last, once: the hotbar follows them.
    pub fn remote_slots(&mut self) -> Option<Slots> {
        self.outgoing.as_mut().and_then(|out| out.slots.take())
    }

    /// The server answered the oldest request waiting (it answers in order).
    pub fn answered(&mut self) {
        if let Some(out) = self.outgoing.as_mut()
            && !out.waiting.is_empty()
        {
            out.waiting.remove(0);
        }
    }

    /// Hold drops as floating, as their lines would have: for a test that
    /// puts drops in the world without making them.
    #[cfg(test)]
    pub fn hold_drops(&mut self, drops: &[ItemDrop]) {
        for drop in drops {
            self.live_drops.insert(drop.id, *drop);
        }
    }

    /// The worms the in-process server carves its columns by: the tier's.
    pub fn set_worms(&mut self, worms: pbd_core::worms::WormField) {
        if self.worms != worms {
            self.worms = worms;
            self.local = None;
        }
    }

    /// Whether the in-process server's worm region serves a player at
    /// `direction` (survival run 11); `true` when there is no server to
    /// warm, or the world is joined (its columns are the host's).
    pub fn worm_region_near(&self, direction: bevy::math::Vec3) -> bool {
        if self.joined() {
            return true;
        }
        self.local
            .as_ref()
            .is_none_or(|server| server.worm_region_near(direction))
    }

    /// The worm field the in-process server carves by: what a region is
    /// gathered with.
    pub fn worm_field(&self) -> pbd_core::worms::WormField {
        self.worms
    }

    /// Hand the in-process server a worm region gathered off the frame
    /// round `centre` with `field`; refused if the field has changed since.
    pub fn set_worm_region(
        &mut self,
        centre: bevy::math::Vec3,
        field: &pbd_core::worms::WormField,
        worms: pbd_core::worms::Worms,
    ) -> bool {
        self.local
            .as_ref()
            .is_some_and(|server| server.set_worm_region(centre, field, worms))
    }

    /// Single player's server: this world's generator and worms, with the
    /// player as player 0 (design 10).
    fn local_server(&self, carried: &Slots) -> pbd_server::Server {
        use pbd_core::net::protocol::{PROTOCOL, PROTOCOL_MIN, ToServer, Versions};
        let versions = Versions {
            protocol: PROTOCOL,
            protocol_min: PROTOCOL_MIN,
            topology: self.identity.topology,
            generator: self.identity.generator,
            content: 0,
            world: self.identity.seed,
        };
        let world = pbd_server::World {
            terrain: *crate::planet::terrain_config(),
            worms: self.worms,
            versions,
        };
        let mut server = pbd_server::Server::new(world, self.world_seconds.unwrap_or(0.0));
        server.set_bucket_sips(crate::survival::rules().drinks.bucket.sips);
        let hello = ToServer::Hello {
            versions,
            key: [0; 16],
            name: String::new(),
        };
        let joined = server.join(0, &hello, carried.clone());
        debug_assert_eq!(joined, Some(0), "single player is player 0");
        // Survival (`survival-mode` task 4.1): the bars the world's record
        // holds, full for a new Survival world, none in Explorer.
        server.set_vitals(
            0,
            pbd_server::survival::vitals_of(
                crate::survival::rules(),
                self.identity.mode(),
                &self.records,
                0,
            ),
        );
        server.drain();
        server
    }

    /// The world's mode (`survival-mode` design 1): Explorer for a world
    /// from before modes.
    pub fn mode(&self) -> pbd_core::survival::WorldMode {
        self.identity.mode()
    }

    /// Tick the player's survival bars on single player's server by `dt_s`
    /// of play (`survival-mode` task 4.1): `None` in an Explorer world, and
    /// on a game joined to another's, whose server keeps them.
    pub fn survive(
        &mut self,
        conditions: &pbd_core::survival::Conditions,
        dt_s: f32,
    ) -> Option<pbd_core::survival::Tick> {
        if self.joined() || !self.mode().is_survival() {
            return None;
        }
        let carried = self.carried.clone().unwrap_or_default();
        let tick = self.with_server(&carried, None, |server, store| {
            server.survive(store, crate::survival::rules(), 0, conditions, dt_s)
        });
        self.note_vitals_kind();
        tick
    }

    /// Something happened to the player (a hit, a meal, a sip, a jump):
    /// decided on single player's server and journaled at once. `None` in
    /// Explorer.
    pub fn survival_act(
        &mut self,
        act: pbd_server::survival::Act,
    ) -> Option<pbd_server::survival::Acted> {
        if self.joined() || !self.mode().is_survival() {
            return None;
        }
        let carried = self.carried.clone().unwrap_or_default();
        let acted = self.with_server(&carried, None, |server, store| {
            server.survival_act(store, crate::survival::rules(), 0, act)
        });
        self.note_vitals_kind();
        acted
    }

    /// The player's survival bars as the server holds them: `None` in
    /// Explorer. Made from the record when the server is not up yet.
    pub fn vitals(&self) -> Option<pbd_core::survival::Vitals> {
        if !self.mode().is_survival() {
            return None;
        }
        match self.local.as_ref() {
            Some(server) => server.vitals(0).cloned(),
            None => pbd_server::survival::vitals_of(
                crate::survival::rules(),
                self.mode(),
                &self.records,
                0,
            ),
        }
    }

    /// Drop single player's server, so the next decision makes it again
    /// from the records: a capture instrument that sets the records.
    pub fn reset_server(&mut self) {
        self.local = None;
    }

    /// MEASUREMENT (a capture instrument, `survival-mode` 4.6): set the
    /// player's bars on the server as they are, journaling them.
    pub fn put_vitals(&mut self, vitals: pbd_core::survival::Vitals) {
        let carried = self.carried.clone().unwrap_or_default();
        self.with_server(&carried, None, |server, store| {
            server.set_vitals(0, Some(vitals));
            server.commit_vitals(store, 0);
        });
    }

    fn note_vitals_kind(&mut self) {
        if self
            .records
            .get(pbd_server::survival::VITALS_KIND, 0)
            .is_some()
        {
            self.note_record_kinds(&[(
                pbd_server::survival::VITALS_KIND,
                pbd_server::survival::VITALS_SCHEMA,
            )]);
        }
    }

    /// Each region's last sequence and digest.
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The id for the next drop. Ids are never reused, so a pickup line names
    /// one drop for the life of the world.
    pub fn next_drop_id(&self) -> u64 {
        self.next_drop
    }

    /// Record a pickup: `left` remain on drop `id` (none: it is gone), and
    /// the rest went into `carried`, which the line carries whole.
    pub fn record_pick(&mut self, id: u64, left: u16, carried: &Slots) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.carried = Some(carried.clone());
        if left == 0 {
            self.live_drops.remove(&id);
        } else if let Some(drop) = self.live_drops.get_mut(&id) {
            drop.count = left;
        }
        self.writer.append(format::pick_line_of(id, left, carried));
        true
    }

    /// Record a stack the player dropped (`drop-and-trash`): the drop and the
    /// slots after it, in one line.
    pub fn record_toss(&mut self, drop: &ItemDrop, carried: &Slots) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.next_drop = self.next_drop.max(drop.id + 1);
        self.live_drops.insert(drop.id, *drop);
        self.carried = Some(carried.clone());
        self.writer.append(format::toss_line_of(drop, carried));
        true
    }

    /// Record the slots after a move in the pack. The same durable path as an
    /// edit: a stack moved and not saved would be back where it was at the
    /// next load, or in two places.
    pub fn record_pack(&mut self, carried: &Slots) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.carried = Some(carried.clone());
        self.writer.append(format::pack_line_of(carried));
        true
    }

    /// Record that the kit's grants up to `version` were dealt, and the hotbar
    /// they were dealt into. The same durable path as an edit, for the same
    /// reason: a grant that showed and did not save would be dealt again on
    /// the next load, or lost, depending on which write won.
    pub fn deal_kit(&mut self, version: u32, carried: &Slots) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.kit = version;
        self.carried = Some(carried.clone());
        self.writer.append(format::kit_line_of(version, carried));
        true
    }

    /// Record a catch: the fish went into `carried`, which the line carries
    /// whole, and the field guide's record grows. The same durable path as an
    /// edit, on the frame of the catch.
    /// Whether this world has landed `species` before.
    pub fn has_caught(&self, species: u16) -> bool {
        self.catches.contains_key(&species)
    }

    pub fn record_catch(&mut self, species: u16, length_cm: u32, carried: &Slots) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.catches.entry(species).or_default().add(length_cm);
        self.carried = Some(carried.clone());
        self.writer
            .append(format::catch_line_of(species, length_cm, carried));
        true
    }

    /// Record the tool slot after a change of tool, on the frame of it.
    pub fn record_hand(&mut self, equipment: &Equipment) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.equipment = Some(*equipment);
        self.writer.append(format::hand_line_of(equipment));
        true
    }

    /// Queue the pose and the world's clock. Whole-file, so it is a replace
    /// rather than an append.
    pub fn snapshot(&mut self, pose: Pose, world_seconds: f64) {
        if world_seconds.is_finite() {
            self.world_seconds = Some(world_seconds);
        }
        let Some(slot) = self.slot.as_mut() else {
            return;
        };
        slot.file.position = Some(pose.position.to_array());
        slot.file.heading = Some(pose.heading.to_array());
        slot.file.pitch = pose.pitch;
        slot.file.selected = pose.selected;
        slot.file.world_seconds = self.world_seconds;
        slot.file.played_unix_s = now_unix_s();
        let path = self.root.join(&slot.id).join(WORLD);
        let body = slot.file.to_ron();
        self.writer.replace(path, body);
    }

    /// Whether the intro cutscene has played in this world.
    pub fn intro_played(&self) -> bool {
        self.intro_played
    }

    /// Mark the intro cutscene played in this world, durably: a small file
    /// beside the pose, written whole.
    pub fn mark_intro_played(&mut self) {
        if self.intro_played {
            return;
        }
        self.intro_played = true;
        let Some(slot) = self.slot.as_ref() else {
            return;
        };
        let path = self.root.join(&slot.id).join(INTRO);
        self.writer.replace(path, "1\n");
    }

    /// Queue the atmosphere's state. Whole-file, like the pose.
    pub fn snapshot_weather(&mut self, bytes: Vec<u8>) {
        let Some(slot) = self.slot.as_ref() else {
            return;
        };
        let path = self.root.join(&slot.id).join(WEATHER);
        self.writer.replace(path, bytes.clone());
        self.weather = Some(bytes);
    }

    /// Queue every craft. Whole-file, like the pose. Refused, and reported
    /// as refused, once the writer has failed: the caller keeps the write
    /// owed rather than believing a craft is saved that is not.
    pub fn snapshot_vehicles(&mut self, file: &VehicleFile) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        self.vehicles = Some(file.clone());
        let Some(slot) = self.slot.as_ref() else {
            return true;
        };
        let body = ron::ser::to_string_pretty(file, ron::ser::PrettyConfig::default())
            .expect("a vehicle file is plain data");
        let path = self.root.join(&slot.id).join(VEHICLES);
        self.writer.replace(path, body);
        true
    }

    /// Queue every ship, whole-file like the craft. Refused once the writer
    /// has failed, and while an unreadable ships file is kept on the disk.
    pub fn snapshot_ships(&mut self, file: &ShipFile) -> bool {
        if self.writer.failure().is_some() || self.ships_kept {
            return false;
        }
        self.ships = Some(file.clone());
        let Some(slot) = self.slot.as_ref() else {
            return true;
        };
        let body = ron::ser::to_string_pretty(file, ron::ser::PrettyConfig::default())
            .expect("a ships file is plain data");
        let path = self.root.join(&slot.id).join(SHIPS);
        self.writer.replace(path, body);
        true
    }

    /// Write the aircraft file whole, through the writer (`vehicle-yards`
    /// design 15), as [`Self::snapshot_ships`] writes the ships'. Refused
    /// once the writer has failed, and while an unreadable file is kept.
    pub fn snapshot_aircraft(&mut self, file: &AircraftFile) -> bool {
        if self.writer.failure().is_some() || self.aircraft_kept {
            return false;
        }
        self.aircraft = Some(file.clone());
        let Some(slot) = self.slot.as_ref() else {
            return true;
        };
        let body = ron::ser::to_string_pretty(file, ron::ser::PrettyConfig::default())
            .expect("an aircraft file is plain data");
        let path = self.root.join(&slot.id).join(AIRCRAFT);
        self.writer.replace(path, body);
        true
    }

    /// The highest sequence the disk has taken: a line queued with a
    /// sequence at or below it is saved. A world with no disk behind it
    /// counts everything as saved, since nothing is ever queued.
    pub fn committed(&self) -> u64 {
        self.writer.committed()
    }

    /// Store records as `author`'s (`world-persistence` decision 11): each
    /// is applied to [`Self::records`] and its line queued, in order. The
    /// last line's sequence comes back; the records are saved once
    /// [`Self::committed`] reaches it. `None`, and nothing stored, once the
    /// writer has failed.
    pub fn store(&mut self, author: &Author, records: Vec<StoredRecord>) -> Option<u64> {
        if self.writer.failure().is_some() {
            return None;
        }
        let mut last = 0;
        for record in records {
            let line = record.line(author);
            fold_glow_pick(&mut self.edits, &record);
            let before = self.records.put(record.clone());
            if author.is_player() {
                self.yields.touch_record(before.as_ref(), &record);
            }
            last = self.writer.append(line);
        }
        Some(last)
    }

    /// Store a record of the player's and the slots after it in one line
    /// (`farming-and-smelting` decision 4): a crop planted or harvested, a
    /// station's job queued or collected. The kind is noted in the identity
    /// the first time it is stored. `false`, and nothing kept, once the
    /// writer has failed.
    pub fn store_with_hands(
        &mut self,
        record: StoredRecord,
        schema_of_kind: u32,
        carried: &Slots,
    ) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        let kind = record.kind.clone();
        fold_glow_pick(&mut self.edits, &record);
        let before = self.records.put(record.clone());
        self.yields.touch_record(before.as_ref(), &record);
        self.carried = Some(carried.clone());
        self.writer.append(format::with_line_of(&record, carried));
        self.note_record_kinds(&[(kind.as_str(), schema_of_kind)]);
        true
    }

    /// The water's own changes (`water-flow` E4): each cell the rule wrote,
    /// a source or a flowing cell at its level, journaled under the water's
    /// author with no slots. They do not pass the yield set: the rule only
    /// ever fills air or drains its own water, so water running into a hole
    /// the player dug is what water does, not the world undoing the player.
    /// `false`, writing nothing, once the writer has failed.
    pub fn accept_water(&mut self, edits: &[Edit]) -> bool {
        self.accept_water_by(&water_author(), edits)
    }

    /// Water moved by a world process other than the rule, under its own
    /// author: a shipyard's pump draining its dock (`vehicle-yards` design
    /// 11), journaled as the water's own changes are, since the pump only
    /// ever takes water out. `false`, writing nothing, once the writer has
    /// failed.
    pub fn accept_water_by(&mut self, author: &Author, edits: &[Edit]) -> bool {
        if self.writer.failure().is_some() {
            return false;
        }
        let author = author.clone();
        for &edit in edits {
            self.edits.set(edit);
            self.ledger.accept(edit, &self.edits);
            self.writer
                .append(format::authored(&author, format::world_edit_line(edit)));
        }
        true
    }

    /// One edit the world made (`falling-sand`: a fall of sand), journaled
    /// under `author` with no slots, as the water's are. It does not pass the
    /// yield set: it follows a player's own edit. `None`, writing nothing,
    /// once the writer has failed.
    pub fn accept_world_edit(&mut self, author: &Author, edit: Edit) -> Option<Sequenced> {
        if self.writer.failure().is_some() {
            return None;
        }
        self.edits.set(edit);
        let sequenced = self.ledger.accept(edit, &self.edits);
        self.writer
            .append(format::authored(author, format::world_edit_line(edit)));
        Some(sequenced)
    }

    /// A world process's changes for a period, taken whole or refused whole
    /// (`world-persistence` decision 6): refused, with nothing written, if
    /// any of it would change a cell or a record field the player has.
    /// Taken, its edits and records are journaled under `author`.
    pub fn propose(&mut self, author: &Author, proposal: Proposal) -> Result<Option<u64>, Refusal> {
        self.yields.check(&proposal, &self.records)?;
        if self.writer.failure().is_some() {
            return Ok(None);
        }
        let mut last = 0;
        for edit in proposal.edits {
            self.edits.set(edit);
            self.ledger.accept(edit, &self.edits);
            last = self
                .writer
                .append(format::authored(author, format::world_edit_line(edit)));
        }
        if !proposal.records.is_empty() {
            last = self.store(author, proposal.records).unwrap_or(last);
        }
        Ok(Some(last))
    }

    /// Record in the identity that the world holds records of these kinds,
    /// at these schema versions: a deliberate upgrade, written once, the
    /// first time a kind is stored.
    pub fn note_record_kinds(&mut self, kinds: &[(&str, u32)]) {
        let mut changed = false;
        for &(kind, schema) in kinds {
            if self.identity.records.get(kind) != Some(&schema) {
                self.identity.records.insert(kind.to_string(), schema);
                changed = true;
            }
        }
        let Some(slot) = self.slot.as_ref().filter(|_| changed) else {
            return;
        };
        let path = self.root.join(&slot.id).join(IDENTITY);
        self.writer.replace(path, self.identity.to_ron());
    }

    /// Wait for everything queued to reach the disk. Called on the way out,
    /// which is the one place a player is already waiting.
    pub fn drain(&self) {
        self.writer.drain();
    }
}

/// The ships file, and whether one is there that this build cannot read
/// (kept, never written over). No file is no ships.
fn read_ships(path: &Path) -> (Option<ShipFile>, bool) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (None, false);
    };
    match pbd_core::vehicle::hex_ship::record::read(&text) {
        Ok(file) => (Some(file), false),
        Err(error) => {
            warn!("{}: {error}; kept as it is", path.display());
            (None, true)
        }
    }
}

/// The aircraft file, and whether one is there that this build cannot
/// read (kept, never written over). No file is no aircraft.
fn read_aircraft(path: &Path) -> (Option<AircraftFile>, bool) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (None, false);
    };
    match pbd_core::vehicle::aircraft::record::read(&text) {
        Ok(file) => (Some(file), false),
        Err(error) => {
            warn!("{}: {error}; kept as it is", path.display());
            (None, true)
        }
    }
}

/// The craft file, or nothing: a world with no craft yet, or a file this
/// build cannot read, which is logged and not a reason to refuse the world.
fn read_vehicles(path: &Path) -> Option<VehicleFile> {
    let text = std::fs::read_to_string(path).ok()?;
    match ron::from_str::<VehicleFile>(&text) {
        Ok(file) if file.version == pbd_core::vehicle::record::RECORD_VERSION => Some(file),
        Ok(file) => {
            warn!(
                "{}: craft layout {} is not this build's",
                path.display(),
                file.version
            );
            None
        }
        Err(error) => {
            warn!("{}: {error}", path.display());
            None
        }
    }
}

/// The slot's identity, written before anything else is done to a slot that
/// predates identities (`world/persistence`: "A save from before
/// identities"): generator 4 and topology 1, keyed exactly if its log already
/// is or it has none, by the old hash if only `edits.log` is there.
fn ensure_identity(directory: &Path, slot: &Slot) -> Identity {
    if let Some(identity) = read_identity(directory) {
        return identity;
    }
    let keys = if directory.join(LOG).exists() || !directory.join(migrate::LEGACY_LOG).exists() {
        KEY_VERSION
    } else {
        0
    };
    let identity = Identity::legacy(slot.file.seed, keys);
    match write_identity(directory, &identity) {
        Ok(()) => info!(
            "'{}' predates identities: recorded as generator {}, topology {}, keys {}",
            slot.id, identity.generator, identity.topology, identity.keys
        ),
        Err(error) => error!("'{}': identity not written: {error}", slot.id),
    }
    identity
}

/// The slot's log, as text: `edits.v1.log` where it exists; otherwise the old
/// `edits.log` migrated to exact keys, written as `edits.v1.log` through the
/// save thread and waited for before the world is shown; otherwise nothing,
/// which is a new world.
fn log_text(directory: &Path, slot: &Slot, writer: &mut SaveWriter) -> String {
    if let Ok(text) = std::fs::read_to_string(directory.join(LOG)) {
        return text;
    }
    let Ok(old) = std::fs::read_to_string(directory.join(migrate::LEGACY_LOG)) else {
        return String::new();
    };
    let started = std::time::Instant::now();
    let position = slot.file.position.map(Vec3::from);
    let (text, report) = migrate::convert(&old, position);
    writer.replace(directory.join(LOG), text.clone());
    writer.drain();
    info!(
        "'{}' migrated to exact cell keys in {:.2} s: {} edits, {} by one cell, {} by the ground, {} by position, {} kept on every candidate {:?}, {} dropped {:?}",
        slot.id,
        started.elapsed().as_secs_f64(),
        report.edits,
        report.unique,
        report.by_surface,
        report.by_position,
        report.ambiguous.len(),
        report.ambiguous,
        report.unknown.len(),
        report.unknown,
    );
    if let Some(failure) = writer.failure() {
        error!("'{}': the migrated log was not written: {failure}", slot.id);
    }
    text
}

/// Replay a log: the edits, the hotbar as the last line that carried one left
/// it, the highest kit version dealt, the catches, the last tool slot, the
/// records and what the player touched, and how many lines were damaged.
fn replay(text: &str) -> Replayed {
    let mut out = Replayed::default();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((author, record)) = format::parse_entry(line) else {
            out.damaged += 1;
            continue;
        };
        match record {
            Record::Edit { edit, drop, slots } => {
                out.edits.set(edit);
                if author.is_player() {
                    out.yields.touch_cell(edit.cell);
                }
                if let Some(drop) = drop {
                    out.next_drop = out.next_drop.max(drop.id + 1);
                    out.drops.insert(drop.id, drop);
                }
                if let Some(slots) = slots {
                    out.carried = Some(slots);
                }
            }
            Record::Pick { id, left, slots } => {
                if left == 0 {
                    out.drops.remove(&id);
                } else if let Some(drop) = out.drops.get_mut(&id) {
                    drop.count = left;
                }
                out.carried = Some(slots);
            }
            Record::Pack { slots } => out.carried = Some(slots),
            Record::Toss { drop, slots } => {
                out.next_drop = out.next_drop.max(drop.id + 1);
                out.drops.insert(drop.id, drop);
                out.carried = Some(slots);
            }
            Record::Kit { version, slots } => {
                out.kit = out.kit.max(version);
                out.carried = Some(slots);
            }
            Record::Catch {
                species,
                length_cm,
                slots,
            } => {
                out.catches.entry(species).or_default().add(length_cm);
                out.carried = Some(slots);
            }
            Record::Hand { equipment } => out.equipment = Some(equipment),
            Record::Stored(record) => {
                if author.is_player() {
                    let before = out.records.get(&record.kind, record.id).cloned();
                    out.yields.touch_record(before.as_ref(), &record);
                }
                out.records.put(record);
            }
            Record::Handed { record, slots } => {
                let before = out.records.get(&record.kind, record.id).cloned();
                out.yields.touch_record(before.as_ref(), &record);
                out.records.put(record);
                out.carried = Some(slots);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbd_core::inventory::Item;
    use pbd_core::terrain::Material;

    /// Dry ground cells near the default spawn, and their tops: what the
    /// in-process server and a direct `accept` both take as a dig.
    fn dry_tops(count: usize) -> Vec<(u32, u16)> {
        use pbd_core::cell_key::{Address, key};
        let terrain = crate::planet::terrain_config();
        let mut out = Vec::new();
        'faces: for face in 0..20u8 {
            for n in 0..40u32 {
                let a = Address {
                    face,
                    level: 11,
                    i: 300 + n * 19,
                    j: 200 + n * 13,
                };
                let Some(cell) = key(a) else { continue };
                let direction = pbd_core::cell_key::key_direction(cell).unwrap();
                let near = pbd_core::worms::gather(
                    &pbd_core::worms::WormField::DEFAULT,
                    terrain,
                    direction,
                    0.0,
                );
                let column = pbd_core::column::generate_edited(
                    &near,
                    &pbd_core::worms::WormField::DEFAULT,
                    terrain,
                    direction,
                    &[],
                );
                let Some(top) = column.surface() else {
                    continue;
                };
                if column.material(top + 1) == Material::Air
                    && (0..pbd_core::column::LAYERS).all(|l| !column.material(l).is_water())
                    && matches!(
                        column.material(top),
                        Material::Grass
                            | Material::Dirt
                            | Material::Stone
                            | Material::Sand
                            | Material::Snow
                    )
                {
                    out.push((cell, top as u16));
                    if out.len() == count {
                        break 'faces;
                    }
                }
            }
        }
        assert_eq!(out.len(), count);
        out
    }

    /// `multiplayer` 4.2: the same digs taken through the in-process server
    /// and straight through `accept` write byte-identical logs, with the
    /// drops they made and the hands after them; and a dig the server
    /// refuses writes nothing.
    #[test]
    fn the_in_process_server_writes_the_save_accept_always_wrote() {
        let root = temporary("server-same");
        let (a, b) = (
            create(&root, "Through the server", 11).unwrap(),
            create(&root, "Straight", 11).unwrap(),
        );
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Stone), 5);
        let digs = dry_tops(4);
        {
            let mut through = WorldSave::open(root.clone(), a.clone());
            let mut straight = WorldSave::open(root.clone(), b.clone());
            for (n, &(cell, top)) in digs.iter().enumerate() {
                for layer in [top, top - 1] {
                    let edit = Edit {
                        cell,
                        layer,
                        material: Material::Air,
                    };
                    let item = Item::Block(Material::Dirt);
                    let drop = ItemDrop {
                        id: through.next_drop_id(),
                        item,
                        count: 1,
                        position: bevy::math::DVec3::new(n as f64, 1.0, 2.0),
                        made_s: 5.0,
                    };
                    let decided = through
                        .decide_edit(edit, pbd_core::accept::Hands::Take, &carried, Some(&drop))
                        .expect("a dig of dry ground is taken");
                    assert_eq!(
                        decided.slots, carried,
                        "a dig floats its block, the hands keep"
                    );
                    assert!(decided.floats.is_some());
                    assert!(straight.accept(edit, Some(&drop), &carried));
                }
            }
            // A second dig of a layer already air is refused, and writes
            // nothing.
            let (cell, top) = digs[0];
            let again = Edit {
                cell,
                layer: top,
                material: Material::Air,
            };
            assert_eq!(
                through.decide_edit(again, pbd_core::accept::Hands::Take, &carried, None),
                Err(pbd_core::net::protocol::Refusal::Unchanged)
            );
            through.drain();
            straight.drain();
            assert_eq!(
                through
                    .ledger()
                    .seq(pbd_core::cell_key::region::of_key(cell).unwrap()),
                straight
                    .ledger()
                    .seq(pbd_core::cell_key::region::of_key(cell).unwrap())
            );
        }
        let log = |slot: &Slot| std::fs::read(root.join(&slot.id).join(LOG)).unwrap();
        assert!(!log(&a).is_empty());
        assert_eq!(log(&a), log(&b), "byte for byte");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `edit-deltas`: a joined game that agreed with the server at a
    /// sequence and then went wrong asks to be caught up from there, folds
    /// in only the changed cells and matches again; a delta that did not
    /// mend it is followed by a whole ask.
    #[test]
    fn a_region_wrong_after_it_agreed_is_caught_up_by_a_delta() {
        let (cell, top) = dry_tops(1)[0];
        let region = pbd_core::cell_key::region::of_key(cell).unwrap();
        let dig = |layer| Edit {
            cell,
            layer,
            material: Material::Air,
        };
        let mut server_edits = Edits::new();
        let mut server_ledger = Ledger::default();
        let mut joined = WorldSave::memory_only();
        joined.join_remote();
        // The region's other work: neighbours dug before, which the delta
        // need not carry.
        let mut a = pbd_core::cell_key::unpack(cell).unwrap();
        let mut earlier: Vec<Edit> = Vec::new();
        for n in 1..8 {
            a.i ^= n;
            if let Some(k) = pbd_core::cell_key::key(a)
                .filter(|&k| pbd_core::cell_key::region::of_key(k) == Some(region))
            {
                earlier.push(Edit {
                    cell: k,
                    ..dig(top)
                });
            }
            a.i ^= n;
        }
        assert!(earlier.len() >= 3);
        earlier.push(dig(top));
        earlier.push(dig(top - 1));
        for (n, &edit) in earlier.iter().enumerate() {
            server_edits.set(edit);
            server_ledger.accept(edit, &server_edits);
            joined.take_change(region, n as u64 + 1, edit);
        }
        let agreed = earlier.len() as u64;
        joined.hear_digest(region, agreed, server_ledger.digest(region));
        assert!(joined.take_resyncs().is_empty(), "agreed");
        // The next change on the server; this game took a wrong one in its
        // place.
        server_edits.set(dig(top - 2));
        server_ledger.accept(dig(top - 2), &server_edits);
        joined.take_change(region, agreed + 1, dig(top - 7));
        let digest = server_ledger.digest(region);
        joined.hear_digest(region, agreed + 1, digest);
        assert_eq!(joined.take_resyncs(), vec![(region, Some(agreed))]);
        let pbd_core::net::ledger::CatchUp::Delta { seq, bytes, .. } =
            server_ledger.catch_up(region, agreed, &server_edits)
        else {
            panic!("a delta")
        };
        let (_, edits) = pbd_core::net::digest::snapshot_edits(&bytes).unwrap();
        joined.take_delta(region, seq, &edits);
        assert_eq!(joined.ledger().digest(region), digest);
        assert_eq!(joined.edits.for_cell(cell), server_edits.for_cell(cell));
        // Wrong again before it next agrees: whole this time.
        joined.take_change(region, agreed + 2, dig(top - 9));
        server_edits.set(dig(top - 3));
        server_ledger.accept(dig(top - 3), &server_edits);
        joined.hear_digest(region, agreed + 2, server_ledger.digest(region));
        assert_eq!(joined.take_resyncs(), vec![(region, None)]);
    }

    /// `multiplayer` design 29: a joined game whose copy of a region is
    /// wrong asks for it once when the server's digest says so, not while
    /// it is behind in sequence; the snapshot replaces the region whole and
    /// its digest then matches the server's, the wrong layer taken out.
    #[test]
    fn a_wrong_region_is_asked_for_once_and_replaced_whole() {
        let (cell, top) = dry_tops(1)[0];
        let region = pbd_core::cell_key::region::of_key(cell).unwrap();
        let dig = |layer| Edit {
            cell,
            layer,
            material: Material::Air,
        };
        // The server's world: two layers dug.
        let mut server_edits = Edits::new();
        let mut server_ledger = Ledger::default();
        for layer in [top, top - 1] {
            server_edits.set(dig(layer));
            server_ledger.accept(dig(layer), &server_edits);
        }
        let mut joined = WorldSave::memory_only();
        joined.join_remote();
        joined.take_change(region, 1, dig(top));
        // A layer the server never had, in this game's copy only.
        joined.take_remote(&[dig(top - 5)]);
        let (seq, digest) = (server_ledger.seq(region), server_ledger.digest(region));
        // Behind in sequence (change 2 is in flight): no ask.
        joined.hear_digest(region, seq, digest);
        assert!(joined.take_resyncs().is_empty());
        joined.take_change(region, 2, dig(top - 1));
        joined.hear_digest(region, seq, digest);
        joined.hear_digest(region, seq, digest);
        assert_eq!(joined.take_resyncs(), vec![(region, None)], "asked once");
        joined.hear_digest(region, seq, digest);
        assert!(joined.take_resyncs().is_empty(), "not again while waiting");
        let snap = server_ledger.snapshot(region, &server_edits);
        let (_, edits) = pbd_core::net::digest::snapshot_edits(&snap.bytes).unwrap();
        let to_tier = joined.take_snapshot(region, snap.seq, &edits);
        assert_eq!(joined.ledger().digest(region), digest);
        assert_eq!(joined.edits.for_cell(cell), server_edits.for_cell(cell));
        assert!(
            to_tier
                .iter()
                .any(|e| e.layer == top - 5 && e.material != Material::Air),
            "the wrong layer goes back to the seed's: {to_tier:?}"
        );
        joined.hear_digest(region, seq, digest);
        assert!(joined.take_resyncs().is_empty(), "it now agrees");
    }

    /// `multiplayer` design 26: the host's sowing through the server writes
    /// the line `store_with_hands` always wrote for it, byte for byte; sowing
    /// again while it grows is refused and writes nothing.
    #[test]
    fn a_sowing_through_the_server_writes_the_same_line() {
        use pbd_core::farming::{Climate, Crop, PLOT_KIND, PLOT_SCHEMA, Plot};
        let root = temporary("plant-same");
        let (a, b) = (
            create(&root, "Through the server", 11).unwrap(),
            create(&root, "Straight", 11).unwrap(),
        );
        let terrain = crate::planet::terrain_config();
        let (cell, top) = dry_tops(60)
            .into_iter()
            .find(|&(cell, top)| {
                let d = pbd_core::cell_key::key_direction(cell).unwrap();
                let h = pbd_core::column::layer_altitude(usize::from(top)) + 1.0;
                Crop::WHEAT.grows_in(Climate::of(pbd_core::planet_gen::biome_at(terrain, d, h)))
            })
            .expect("wheat ground among the dry tops");
        let till = Edit {
            cell,
            layer: top,
            material: Material::Tilled,
        };
        let mut carried = Slots::new();
        carried.give(Item::Good(Crop::WHEAT.row().seed), 3);
        {
            let mut through = WorldSave::open(root.clone(), a.clone());
            let mut straight = WorldSave::open(root.clone(), b.clone());
            assert!(through.accept(till, None, &carried));
            assert!(straight.accept(till, None, &carried));
            let after = through
                .decide_plant((cell, top, 0), 12.5, &carried)
                .expect("a seed on tilled soil in its climate is sown");
            assert_eq!(after.get(0).map(|s| s.count), Some(2));
            let plot = Plot::sown(top, Crop::WHEAT, 12.5);
            let record = StoredRecord::of(PLOT_KIND, u64::from(cell), PLOT_SCHEMA, &plot);
            assert!(straight.store_with_hands(record, PLOT_SCHEMA, &after));
            assert_eq!(
                through.decide_plant((cell, top, 0), 13.0, &after),
                Err(pbd_core::net::protocol::Refusal::Growing)
            );
            through.drain();
            straight.drain();
        }
        let log = |slot: &Slot| std::fs::read(root.join(&slot.id).join(LOG)).unwrap();
        assert_eq!(log(&a), log(&b), "byte for byte");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `tree-saplings` 5.2: a sapling is planted only where the cell's tree
    /// was felled, once, with one sapling taken; when it is due the world
    /// stands the tree again and marks it grown, and a reopened save reads
    /// both back. A save with no `sapling` record grows nothing.
    #[test]
    fn a_sapling_planted_on_a_felled_tree_grows_it_back() {
        use pbd_core::gather::{TREE_KIND, TREE_SCHEMA, TreeTaken};
        use pbd_core::goods::Good;
        use pbd_core::saplings::{SAPLING_KIND, Sapling, SaplingSettings};
        let root = temporary("sapling-grows");
        let slot = create(&root, "Saplings", 12).unwrap();
        let (cell, top) = dry_tops(1)[0];
        let settings = SaplingSettings::default();
        let mut carried = Slots::new();
        carried.give(Item::Good(Good::SAPLING), 2);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.grow_saplings(&settings, 1.0e9), 0, "nothing planted");
            // Earth to plant in (already earth is fine: then nothing changes).
            let _ = save.accept(
                Edit {
                    cell,
                    layer: top,
                    material: Material::Dirt,
                },
                None,
                &carried,
            );
            assert_eq!(
                save.decide_plant_sapling((cell, top, 0), 4, 10.0, &carried),
                Err(pbd_core::net::protocol::Refusal::NotTilled),
                "no felled tree here"
            );
            let felled = StoredRecord::of(
                TREE_KIND,
                u64::from(cell),
                TREE_SCHEMA,
                &TreeTaken { logs: 4 },
            );
            assert!(save.store_with_hands(felled, TREE_SCHEMA, &carried));
            let after = save
                .decide_plant_sapling((cell, top, 0), 4, 10.0, &carried)
                .expect("a sapling on a felled tree's earth is planted");
            assert_eq!(after.count(Item::Good(Good::SAPLING)), 1);
            assert_eq!(
                save.decide_plant_sapling((cell, top, 0), 4, 11.0, &after),
                Err(pbd_core::net::protocol::Refusal::Growing)
            );
            let day = f64::from(pbd_core::daylight::DAY_S);
            assert_eq!(save.grow_saplings(&settings, 10.0 + day), 0, "still young");
            let due = 10.0 + day * settings.grow_days;
            assert_eq!(save.grow_saplings(&settings, due), 1);
            assert_eq!(save.grow_saplings(&settings, due + 1.0), 0, "once");
            save.drain();
        }
        let listed = list(&root);
        let reopened = WorldSave::open(root.clone(), listed[0].clone());
        let tree: TreeTaken = reopened
            .records
            .get(TREE_KIND, u64::from(cell))
            .and_then(|r| r.read())
            .unwrap();
        assert_eq!(tree.logs, 0, "the tree stands again");
        let sapling: Sapling = reopened
            .records
            .get(SAPLING_KIND, u64::from(cell))
            .and_then(|r| r.read())
            .unwrap();
        assert!(sapling.grown);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `regrow-everything` 4.2: grass seed is sown on bare dirt through the
    /// server, once, with one seed taken; a grown tree's record stands until
    /// its logs are taken; a reopened save reads the plant back, grown on
    /// the clock; and the old generic sapling still has its own rule.
    #[test]
    fn a_propagule_is_planted_grows_and_survives_a_reload() {
        use pbd_core::goods::Good;
        use pbd_core::regrow::{PLANT_KIND, PLANT_SCHEMA, Planted, RegrowSettings};
        let root = temporary("regrow");
        let slot = create(&root, "Regrow", 12).unwrap();
        let tops = dry_tops(2);
        let (cell, top) = tops[0];
        let mut carried = Slots::new();
        carried.give(Item::Good(Good::GRASS_SEED), 2);
        carried.give(Item::Good(Good::SAPLING), 1);
        let settings = RegrowSettings::default();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            let _ = save.accept(
                Edit {
                    cell,
                    layer: top,
                    material: Material::Dirt,
                },
                None,
                &carried,
            );
            let seed_slot = (0..64)
                .find(|&i| {
                    carried
                        .get(i)
                        .is_some_and(|s| s.item == Item::Good(Good::GRASS_SEED))
                })
                .unwrap();
            assert_eq!(
                save.decide_plant_propagule((cell, top, seed_slot), true, 4, 10.0, &carried),
                Err(pbd_core::net::protocol::Refusal::Growing),
                "a standing tree holds the cell"
            );
            let after = save
                .decide_plant_propagule((cell, top, seed_slot), false, 4, 10.0, &carried)
                .expect("grass seed on bare dirt is sown");
            assert_eq!(after.count(Item::Good(Good::GRASS_SEED)), 1);
            assert_eq!(
                save.decide_plant_propagule((cell, top, seed_slot), false, 4, 11.0, &after),
                Err(pbd_core::net::protocol::Refusal::Growing),
                "not twice"
            );
            // A planted pine, grown, felled log by log on its own record.
            let (pine_cell, pine_top) = tops[1];
            let pine = Planted {
                plant: "pine".into(),
                layer: pine_top,
                planted_s: 0.0,
                logs: 0,
                picked_s: None,
            };
            let grown = settings.tree_days * f64::from(pbd_core::daylight::DAY_S);
            assert!(pine.standing_tree(&settings, grown, 4));
            let felled = StoredRecord::of(
                PLANT_KIND,
                u64::from(pine_cell),
                PLANT_SCHEMA,
                &Planted { logs: 4, ..pine },
            );
            assert!(save.store_with_hands(felled, PLANT_SCHEMA, &after));
            assert!(
                !save
                    .planted(pine_cell)
                    .unwrap()
                    .standing_tree(&settings, grown, 4),
                "felled"
            );
            // The old sapling: still refused off a felled tree's ground.
            let sap_slot = (0..64)
                .find(|&i| {
                    after
                        .get(i)
                        .is_some_and(|s| s.item == Item::Good(Good::SAPLING))
                })
                .unwrap();
            assert_eq!(
                save.decide_plant_sapling((tops[1].0, tops[1].1, sap_slot), 4, 10.0, &after),
                Err(pbd_core::net::protocol::Refusal::NotTilled)
            );
            save.drain();
        }
        let listed = list(&root);
        let reopened = WorldSave::open(root.clone(), listed[0].clone());
        let grass = reopened.planted(cell).expect("the plant reads back");
        assert_eq!((grass.plant.as_str(), grass.layer), ("grass", top));
        assert_eq!(grass.stage(&settings, 10.0), Some(0));
        let day = f64::from(pbd_core::daylight::DAY_S);
        assert_eq!(
            grass.stage(&settings, 10.0 + day * settings.grass_days),
            None
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `multiplayer` design 25: the host's toss through the server writes the
    /// line `record_toss` always wrote, byte for byte.
    #[test]
    fn a_toss_through_the_server_writes_the_same_line() {
        let root = temporary("toss-same");
        let (a, b) = (
            create(&root, "Through the server", 11).unwrap(),
            create(&root, "Straight", 11).unwrap(),
        );
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Stone), 5);
        let centre = bevy::math::DVec3::new(3.0, 4801.5, -2.0);
        {
            let mut through = WorldSave::open(root.clone(), a.clone());
            let mut straight = WorldSave::open(root.clone(), b.clone());
            let (after, drop) = through
                .decide_toss(0, 2, centre, 77.5, &carried)
                .expect("a toss of what the slot holds is taken");
            assert_eq!(after.get(0).map(|s| s.count), Some(3));
            let mut by_hand = ItemDrop {
                id: straight.next_drop_id(),
                item: Item::Block(Material::Stone),
                count: 2,
                position: pbd_core::drops::scattered(centre, straight.next_drop_id()),
                made_s: 77.5,
            };
            by_hand.count = 2;
            assert_eq!(drop, by_hand);
            assert!(straight.record_toss(&by_hand, &after));
            assert_eq!(
                through.decide_toss(0, 9, centre, 78.0, &after),
                Err(pbd_core::net::protocol::Refusal::EmptySlot)
            );
            through.drain();
            straight.drain();
        }
        let log = |slot: &Slot| std::fs::read(root.join(&slot.id).join(LOG)).unwrap();
        assert_eq!(log(&a), log(&b), "byte for byte");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `multiplayer` design 22: on a hosted world a guest's place and pack
    /// move are decided against the guest's slots, but the host's save, whose
    /// lines are all player 0's, keeps the host's own slots, in memory and
    /// after a reload.
    #[test]
    fn a_guests_hands_never_become_the_hosts_slots() {
        use pbd_core::accept::PackMove;
        use pbd_core::net::protocol::{PROTOCOL, PROTOCOL_MIN, Request, ToServer, Versions};
        let root = temporary("guest-hands");
        let slot = create(&root, "Hosted", 11).unwrap();
        let mut host = Slots::new();
        host.give(Item::Block(Material::Dirt), 7);
        let mut guest = Slots::new();
        guest.give(Item::Block(Material::Stone), 4);
        let (cell, top) = dry_tops(1)[0];
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(save.record_pack(&host));
            let hello = ToServer::Hello {
                versions: Versions {
                    protocol: PROTOCOL,
                    protocol_min: PROTOCOL_MIN,
                    topology: pbd_core::terrain::TOPOLOGY_VERSION,
                    generator: 0,
                    content: 0,
                    world: 0,
                },
                key: [9; 16],
                name: String::new(),
            };
            let player = save.serve_join(7, &hello, &guest, None).expect("joined");
            assert_ne!(player, 0);
            save.serve(
                player,
                ToServer::Request {
                    id: 1,
                    request: Request::Place {
                        cell,
                        layer: top + 1,
                        slot: 0,
                    },
                },
            );
            save.serve(
                player,
                ToServer::Request {
                    id: 2,
                    request: Request::Pack(PackMove::Send { index: 0 }),
                },
            );
            let sent = save.take_outbox();
            assert!(
                sent.iter().any(|(_, m)| matches!(
                    m,
                    pbd_core::net::protocol::ToClient::Accepted { id: 1, .. }
                )),
                "the guest's place is taken: {sent:?}"
            );
            assert_eq!(save.carried.as_ref(), Some(&host), "in memory");
            // The guest digs the block back up: its drop is made by the
            // store, written with the dig, and told to everyone (design 23).
            save.serve(
                player,
                ToServer::Request {
                    id: 3,
                    request: Request::Dig {
                        cell,
                        layer: top + 1,
                    },
                },
            );
            let made: Vec<_> = save
                .take_outbox()
                .into_iter()
                .filter_map(|(_, m)| match m {
                    pbd_core::net::protocol::ToClient::Drop { drop } => Some(drop),
                    _ => None,
                })
                .collect();
            assert_eq!(made.len(), 2, "the host and the guest are told");
            assert_eq!(made[0].item, Item::Block(Material::Stone));
            let radius = made[0].position.length();
            assert!(
                (radius - f64::from(crate::planet::planet_radius())).abs() < 200.0,
                "at the cell, in the body's frame: {radius}"
            );
            assert_eq!(save.carried.as_ref(), Some(&host), "still the host's");

            save.drain();
        }
        let again = WorldSave::open(root.clone(), slot);
        assert_eq!(again.carried.as_ref(), Some(&host), "after a reload");
        assert!(
            again
                .drops
                .iter()
                .any(|d| d.item == Item::Block(Material::Stone)),
            "the guest's drop is in the save"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `multiplayer` design 19: pack moves and pickups through the
    /// in-process server write what `record_pack` and `record_pick` always
    /// wrote; a pickup of a drop that is gone is refused and writes nothing.
    #[test]
    fn pack_moves_and_pickups_through_the_server_write_the_same_lines() {
        use pbd_core::accept::PackMove;
        use pbd_core::net::protocol::Refusal as Refused;
        let root = temporary("server-hands");
        let (a, b) = (
            create(&root, "Through the server", 12).unwrap(),
            create(&root, "Straight", 12).unwrap(),
        );
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Stone), 20);
        {
            let mut through = WorldSave::open(root.clone(), a.clone());
            let mut straight = WorldSave::open(root.clone(), b.clone());
            let mut slots = carried.clone();
            for mv in [
                PackMove::Shift {
                    from: 0,
                    to: 14,
                    count: 8,
                },
                PackMove::Send { index: 14 },
                PackMove::Trash { index: 0, count: 2 },
            ] {
                let moved = through
                    .decide_pack(mv, &slots)
                    .expect("a move of a held stack");
                assert_eq!(Ok(moved.clone()), pbd_core::accept::pack(&slots, mv));
                assert!(straight.record_pack(&moved));
                slots = moved;
            }
            // A toss makes a drop in both; the pickup takes it back.
            let drop = ItemDrop {
                id: through.next_drop_id(),
                item: Item::Block(Material::Stone),
                count: 4,
                position: bevy::math::DVec3::new(1.0, 2.0, 3.0),
                made_s: 9.0,
            };
            let mut tossed = slots.clone();
            tossed.take(1, 4);
            assert!(through.record_toss(&drop, &tossed));
            assert!(straight.record_toss(&drop, &tossed));
            let (picked, left) = through
                .decide_pick(drop.id, &tossed)
                .expect("a floating drop");
            assert_eq!(left, 0);
            assert!(straight.record_pick(drop.id, left, &picked));
            assert_eq!(through.decide_pick(drop.id, &picked), Err(Refused::Gone));
            through.drain();
            straight.drain();
        }
        let log = |slot: &Slot| std::fs::read(root.join(&slot.id).join(LOG)).unwrap();
        assert!(!log(&a).is_empty());
        assert_eq!(log(&a), log(&b), "byte for byte");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_intro_plays_once_per_world_and_an_old_world_has_not_seen_it() {
        let root = temporary("intro-once");
        let slot = create(&root, "Intro", 11).unwrap();
        // a world from before the flag: no file, so not played
        let mut save = WorldSave::open(root.clone(), slot.clone());
        assert!(!save.intro_played());
        save.mark_intro_played();
        assert!(save.intro_played());
        save.drain();
        drop(save);
        let again = WorldSave::open(root.clone(), slot);
        assert!(again.intro_played(), "kept across a reopen");
        // another world has its own
        let other = WorldSave::open(root.clone(), create(&root, "Other", 11).unwrap());
        assert!(!other.intro_played());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pbd-slots-{name}-{}-{}",
            std::process::id(),
            now_unix_s()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A name is text and a directory is a path, and the one thing the
    /// translation must never do is fail to produce one.
    #[test]
    fn every_name_becomes_a_legal_distinct_directory() {
        assert_eq!(slot_id("Caves"), "caves");
        assert_eq!(slot_id("My World 2"), "my-world-2");
        assert_eq!(slot_id("  spaced  "), "spaced");
        assert_eq!(slot_id("../../etc"), "etc");
        assert!(!slot_id("???").is_empty(), "a name still gets a world");
        assert!(slot_id(&"x".repeat(200)).len() <= NAME_MAX);
    }

    /// Create, list, delete. The list's ORDER is the part worth pinning: a
    /// save list that reorders itself between launches is one a player cannot
    /// learn.
    #[test]
    fn slots_are_made_listed_in_a_stable_order_and_removed() {
        let root = temporary("index");
        let first = create(&root, "Alpha", 7).unwrap();
        let mut second = create(&root, "Beta", 7).unwrap();
        // Beta was played later, so it is first.
        second.file.played_unix_s = first.file.played_unix_s + 10;
        std::fs::write(root.join(&second.id).join(WORLD), second.file.to_ron()).unwrap();
        let listed = list(&root);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, second.id, "newest played first");
        assert_eq!(list(&root), listed, "and the same order every time");

        // A second world of the same name is its own world, never the first.
        let twin = create(&root, "Alpha", 7).unwrap();
        assert_ne!(twin.id, first.id);
        assert_eq!(list(&root).len(), 3);

        delete(&root, &first.id).unwrap();
        assert_eq!(list(&root).len(), 2);
        assert!(list(&root).iter().all(|slot| slot.id != first.id));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Nothing outside the saves root is deletable, whatever a caller believes
    /// an id to be.
    #[test]
    fn delete_refuses_anything_that_is_not_a_slot() {
        let root = temporary("escape");
        std::fs::create_dir_all(&root).unwrap();
        for id in ["", "..", "../..", "a/b", "a\\b"] {
            assert!(delete(&root, id).is_err(), "{id:?} was allowed");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One craft left at anchor: what a vehicle file holds.
    fn parked() -> VehicleFile {
        use pbd_core::vehicle::{Craft, Hulls, Kind, spec::VehicleSpecs};
        let specs = std::sync::Arc::new(VehicleSpecs::default());
        let hulls = Hulls::new(&specs);
        let mut craft = Craft::new(
            Kind::Loon,
            7,
            specs,
            hulls,
            pbd_core::DVec3::new(0.0, 4799.5, 0.0),
            pbd_core::DQuat::IDENTITY,
        );
        craft.mooring = Some(pbd_core::vehicle::Mooring {
            at: pbd_core::DVec3::new(0.0, 4790.0, -3.0),
            length: 30.0,
            anchored: true,
        });
        VehicleFile {
            version: pbd_core::vehicle::record::RECORD_VERSION,
            next_id: 8,
            vehicles: vec![craft.record()],
        }
    }

    /// A sloop afloat: what a ships file holds.
    fn a_ship() -> ShipFile {
        use pbd_core::vehicle::hex_ship::{
            ShipConfig,
            record::{SHIP_RECORD_VERSION, ShipPose, ShipRecord},
        };
        let config = ShipConfig::shipped().unwrap();
        let design = config.preset("sloop").unwrap();
        let pose = ShipPose {
            position: pbd_core::DVec3::new(3.0, 4799.2, -8.0),
            orientation: pbd_core::DQuat::from_rotation_y(1.1),
            velocity: pbd_core::DVec3::ZERO,
            angular_velocity: pbd_core::DVec3::ZERO,
        };
        ShipFile {
            version: SHIP_RECORD_VERSION,
            next_id: 2,
            ships: vec![ShipRecord::new(1, &config, &design, "planet:0", pose)],
        }
    }

    /// `vehicle-yards` 5.5b: a ship comes back cell for cell; a world from
    /// before ships opens with none; a ships file this build cannot read is
    /// kept and never written over.
    #[test]
    fn a_ship_survives_a_reload_and_an_unreadable_file_is_kept() {
        let root = temporary("ships");
        let slot = create(&root, "Ships", 77).unwrap();
        {
            let save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.ships, None, "a world from before ships has none");
        }
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(save.snapshot_ships(&a_ship()));
            save.drain();
        }
        let listed = list(&root);
        let reopened = WorldSave::open(root.clone(), listed[0].clone());
        assert_eq!(
            reopened.ships,
            Some(a_ship()),
            "cell for cell, where it was"
        );
        drop(reopened);
        let path = root.join(&slot.id).join(SHIPS);
        std::fs::write(&path, "(version: 9, next_id: 1, ships: [])").unwrap();
        {
            let mut save = WorldSave::open(root.clone(), list(&root)[0].clone());
            assert_eq!(save.ships, None);
            assert!(!save.snapshot_ships(&a_ship()), "refused, not written over");
            save.drain();
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "(version: 9, next_id: 1, ships: [])"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `vehicle-yards` design 15: an aircraft comes back; a world from
    /// before aircraft opens with none; a file this build cannot read is
    /// kept and never written over.
    #[test]
    fn an_aircraft_survives_a_reload_and_an_unreadable_file_is_kept() {
        use pbd_core::vehicle::aircraft::{AircraftConfig, record::*};
        let config = AircraftConfig::shipped().unwrap();
        let file = AircraftFile {
            version: AIRCRAFT_RECORD_VERSION,
            next_id: 2,
            aircraft: vec![AircraftRecord::plane(
                1,
                &config,
                &config.plane_preset("gull").unwrap(),
                Livery::default(),
                "planet:0",
                pbd_core::DVec3::new(3.0, 4799.2, -8.0),
                pbd_core::DQuat::IDENTITY,
            )],
        };
        let root = temporary("aircraft");
        let slot = create(&root, "Aircraft", 78).unwrap();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.aircraft, None, "a world from before aircraft has none");
            assert!(save.snapshot_aircraft(&file));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), slot.clone());
        assert_eq!(reopened.aircraft, Some(file.clone()));
        drop(reopened);
        let path = root.join(&slot.id).join(AIRCRAFT);
        std::fs::write(&path, "(version: 9, next_id: 1, aircraft: [])").unwrap();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.aircraft, None);
            assert!(!save.snapshot_aircraft(&file), "refused, not written over");
            save.drain();
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "(version: 9, next_id: 1, aircraft: [])"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The whole feature, end to end and on the disk: dig, put the pose down,
    /// and open it again as another run would.
    #[test]
    fn a_world_comes_back_with_its_edits_its_hotbar_and_its_pose() {
        let root = temporary("round");
        let slot = create(&root, "Round Trip", 4242).unwrap();
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Grass), 3);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            for layer in [218u16, 217] {
                carried.give(Item::Block(Material::Dirt), 1);
                assert!(save.accept(
                    Edit {
                        cell: 4_123_456_789,
                        layer,
                        material: Material::Air,
                    },
                    None,
                    &carried
                ));
            }
            save.snapshot(
                Pose {
                    position: Vec3::new(10.0, 20.0, 30.0),
                    heading: Vec3::new(0.0, 0.0, 1.0),
                    pitch: -0.25,
                    selected: 3,
                },
                40.5 * 2880.0,
            );
            save.snapshot_weather(vec![7, 1, 2, 3]);
            assert!(save.snapshot_vehicles(&parked()));
            save.drain();
        }
        let listed = list(&root);
        let reopened = WorldSave::open(root.clone(), listed[0].clone());
        assert_eq!(
            reopened.edits.for_cell(4_123_456_789),
            &[(218, Material::Air), (217, Material::Air)],
            "every edit, in the order they apply"
        );
        assert_eq!(reopened.carried.as_ref(), Some(&carried), "and the hotbar");
        assert_eq!(reopened.kit, 0, "no kit line was written");
        let pose = reopened.pose.expect("and the pose");
        assert_eq!(pose.position, Vec3::new(10.0, 20.0, 30.0));
        assert_eq!(pose.selected, 3);
        assert!((pose.pitch + 0.25).abs() < 1e-6);
        assert_eq!(reopened.world_seconds, Some(40.5 * 2880.0), "and the clock");
        assert_eq!(reopened.weather, Some(vec![7, 1, 2, 3]), "and the weather");
        assert_eq!(
            reopened.vehicles,
            Some(parked()),
            "and every craft, where it was left"
        );
        assert_eq!(reopened.slot().unwrap().file.seed, 4242, "and its world");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A kit line is the last word on the hotbar and on the version dealt,
    /// and it survives the reopen like an edit does.
    #[test]
    fn a_dealt_kit_comes_back_with_its_version_and_its_hotbar() {
        let root = temporary("kit");
        let slot = create(&root, "Kit", 9).unwrap();
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Grass), 3);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(save.accept(
                Edit {
                    cell: 77,
                    layer: 200,
                    material: Material::Air,
                },
                None,
                &carried
            ));
            carried.give(Item::Block(Material::Torch), 16);
            assert!(save.deal_kit(3, &carried));
            assert_eq!(save.kit, 3);
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(reopened.kit, 3);
        assert_eq!(reopened.carried.as_ref(), Some(&carried));
        assert_eq!(reopened.edits.for_cell(77), &[(200, Material::Air)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `tool-crafting` task 3.1: a world made by this build owns no tools,
    /// and still owns none after it has been played and reopened; a tool it
    /// makes comes back with its tier; a world from before (no `tools` in its
    /// identity, no `hand` line) opens with all four at the stone tier.
    #[test]
    fn a_new_world_owns_no_tools_and_an_old_one_keeps_four() {
        use crate::fish::ToolSlot;
        use pbd_core::inventory::{Equipment, Tier, Tool};
        let root = temporary("tools");
        let slot = create(&root, "Tools", 5).unwrap();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(save.identity.crafts_its_tools());
            assert!(ToolSlot::restore(&save).tools().is_empty());
            assert!(save.accept(
                Edit {
                    cell: 77,
                    layer: 200,
                    material: Material::Air,
                },
                None,
                &Slots::new()
            ));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert!(
            ToolSlot::restore(&reopened).tools().is_empty(),
            "played and reopened, still nothing owned"
        );
        {
            let mut save = reopened;
            let mut kit = Equipment::new_world();
            kit.grant(Tool::Pickaxe, Tier::Iron).unwrap();
            kit.hold(Tool::Pickaxe);
            assert!(save.record_hand(&kit));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        let tools = ToolSlot::restore(&reopened);
        assert_eq!(tools.tier(Tool::Pickaxe), Some(Tier::Iron));
        assert_eq!(tools.held(), Some(Tool::Pickaxe));
        assert_eq!(tools.tools(), vec![Tool::Pickaxe]);
        // An old world: its identity written before `tools` existed.
        let old = root.join(&list(&root)[0].id).join(IDENTITY);
        std::fs::write(&old, "(seed: 5, generator: 4, topology: 1, keys: 1)").unwrap();
        std::fs::remove_file(root.join(&list(&root)[0].id).join(LOG)).unwrap();
        let old_world = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert!(!old_world.identity.crafts_its_tools());
        let tools = ToolSlot::restore(&old_world);
        assert_eq!(tools.tiers(), [Some(Tier::Stone); 4], "all four, stone");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A catch and a change of tool come back from the disk: the fish in the
    /// hotbar, the field guide's count and best, and the tool in hand.
    #[test]
    fn catches_and_the_tool_in_hand_come_back() {
        use pbd_core::inventory::Tool;
        let root = temporary("catch");
        let slot = create(&root, "Catch", 11).unwrap();
        let mut carried = Slots::new();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            carried.give(Item::Fish(5), 1);
            assert!(save.record_catch(5, 44, &carried));
            carried.give(Item::Fish(5), 1);
            assert!(save.record_catch(5, 39, &carried));
            carried.give(Item::Fish(0), 1);
            assert!(save.record_catch(0, 15, &carried));
            let mut hand = Equipment::default();
            hand.hold(Tool::Shovel);
            assert!(save.record_hand(&hand));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(reopened.carried.as_ref(), Some(&carried));
        assert_eq!(
            reopened.catches.get(&5),
            Some(&CatchRecord {
                count: 2,
                best_cm: 44
            })
        );
        assert_eq!(reopened.catches.get(&0).map(|r| r.count), Some(1));
        assert_eq!(
            reopened.equipment.map(|e| e.held()),
            Some(Some(Tool::Shovel))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A dig's drop floats on across a reopen with what is left on it; a
    /// drop picked up whole does not; a pack move's slots come back; and the
    /// next drop's id is past every id the log names, so a pickup line never
    /// names two drops.
    #[test]
    fn drops_pickups_and_pack_moves_come_back() {
        use pbd_core::drops::ItemDrop;
        let root = temporary("drops");
        let slot = create(&root, "Drops", 12).unwrap();
        let drop = |id: u64, material| ItemDrop {
            id,
            item: Item::Block(material),
            count: 1,
            position: bevy::math::DVec3::new(1.25, 300.5, -2.0),
            made_s: 1000.0 + id as f64,
        };
        let dig = |layer| Edit {
            cell: 55,
            layer,
            material: Material::Air,
        };
        let mut carried = Slots::new();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.next_drop_id(), 0);
            assert!(save.accept(dig(200), Some(&drop(0, Material::Dirt)), &carried));
            assert!(save.accept(dig(199), Some(&drop(1, Material::Stone)), &carried));
            assert_eq!(save.next_drop_id(), 2);
            carried.give(Item::Block(Material::Dirt), 1);
            assert!(save.record_pick(0, 0, &carried));
            carried.send(0);
            assert!(save.record_pack(&carried));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(reopened.drops, vec![drop(1, Material::Stone)]);
        assert_eq!(reopened.next_drop_id(), 2);
        assert_eq!(reopened.carried.as_ref(), Some(&carried));
        assert!(
            reopened.carried.unwrap().get(10).is_some(),
            "sent to the pack"
        );
        assert_eq!(reopened.edits.for_cell(55).len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The memory-only world is what a capture and a test run on: everything
    /// works, nothing is written, and nothing claims to have been.
    #[test]
    fn a_world_with_no_disk_accepts_edits_and_saves_nothing() {
        let mut save = WorldSave::memory_only();
        assert!(save.accept(
            Edit {
                cell: 1,
                layer: 2,
                material: Material::Air
            },
            None,
            &Slots::new()
        ));
        assert_eq!(save.edits.len(), 1);
        assert_eq!(save.pending(), 0);
        assert!(save.slot().is_none());
    }

    /// An old save's `edits.log` is migrated once to `edits.v1.log`
    /// (`exact-cell-keys` 4.1, 4.2): its edit lands on the exact key and its
    /// other lines come along; `edits.log` is left byte for byte; a second
    /// open reads the new log and does not migrate again; and new edits go to
    /// the new log alone.
    #[test]
    fn an_old_save_is_migrated_once_and_its_old_log_is_left_alone() {
        use pbd_core::cell_key::{self, Address};
        let root = temporary("migrate");
        let slot = create(&root, "Old World", 4242).unwrap();
        let directory = root.join(&slot.id);
        let cell = Address {
            face: 7,
            level: 11,
            i: 300,
            j: 400,
        };
        let (hash, key) = (cell_key::old_hash(cell), cell_key::key(cell).unwrap());
        let kit = "kit 3 - - - - - - - - - -";
        let old = format!("{hash} 150 0\n{kit}\n");
        let legacy = directory.join(migrate::LEGACY_LOG);
        std::fs::write(&legacy, &old).unwrap();
        {
            let save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.edits.for_cell(key), &[(150, Material::Air)]);
            assert!(save.edits.for_cell(hash).is_empty(), "nothing by the hash");
            assert_eq!(save.kit, 3, "the other lines came along");
        }
        assert_eq!(
            std::fs::read_to_string(directory.join(LOG)).unwrap(),
            format!("{key} 150 0\n{kit}\n")
        );
        assert_eq!(std::fs::read_to_string(&legacy).unwrap(), old, "untouched");

        // A line added to the old log now is never read: the second open
        // takes the new log and does not migrate again.
        let grown = format!("{old}{hash} 149 0\n");
        std::fs::write(&legacy, &grown).unwrap();
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.edits.for_cell(key), &[(150, Material::Air)]);
            assert!(save.accept(
                Edit {
                    cell: key,
                    layer: 151,
                    material: Material::Stone,
                },
                None,
                &Slots::new()
            ));
            save.drain();
        }
        let v1 = std::fs::read_to_string(directory.join(LOG)).unwrap();
        assert_eq!(v1.lines().count(), 3);
        assert!(
            v1.lines()
                .last()
                .unwrap()
                .starts_with(&format!("{key} 151 1 "))
        );
        assert_eq!(
            std::fs::read_to_string(&legacy).unwrap(),
            grown,
            "never written"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// NEW WORLD while a world is open (`new-world-arrival`): the open world
    /// is written and drained, the new one is its own directory and opens
    /// with no edits, no pose, no clock and no weather, and nothing done in
    /// it touches a byte of the old world's files.
    #[test]
    fn a_new_world_made_while_one_is_open_is_its_own_and_leaves_the_old_alone() {
        let root = temporary("new-while-open");
        let old = create(&root, "Old", 4242).unwrap();
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Dirt), 1);
        let mut open = WorldSave::open(root.clone(), old.clone());
        assert!(open.accept(
            Edit {
                cell: 77,
                layer: 200,
                material: Material::Air,
            },
            None,
            &carried
        ));
        open.snapshot(
            Pose {
                position: Vec3::new(4279.3, 2305.0, 112.1),
                heading: Vec3::X,
                pitch: 0.0,
                selected: 1,
            },
            1440.0,
        );
        open.snapshot_weather(vec![1, 2, 3]);
        open.drain();
        let files = |id: &str| -> Vec<(PathBuf, Vec<u8>)> {
            let mut all: Vec<_> = std::fs::read_dir(root.join(id))
                .unwrap()
                .map(|e| {
                    let path = e.unwrap().path();
                    let bytes = std::fs::read(&path).unwrap();
                    (path, bytes)
                })
                .collect();
            all.sort();
            all
        };
        let before = files(&old.id);
        // The new world is made while the old is still open, and opened in
        // its place.
        let new = create(&root, "Old", 4242).unwrap();
        assert_ne!(
            new.id, old.id,
            "its own directory, even under the same name"
        );
        drop(open);
        let mut fresh = WorldSave::open(root.clone(), new.clone());
        assert!(fresh.edits.is_empty(), "none of the old world's edits");
        assert!(fresh.pose.is_none(), "no pose: it starts at the spawn");
        assert!(fresh.world_seconds.is_none(), "and on the new-world clock");
        assert!(fresh.weather.is_none(), "under its own sky");
        assert!(fresh.accept(
            Edit {
                cell: 78,
                layer: 200,
                material: Material::Air,
            },
            None,
            &carried
        ));
        fresh.snapshot(
            Pose {
                position: Vec3::new(1.0, 2.0, 3.0),
                heading: Vec3::X,
                pitch: 0.0,
                selected: 0,
            },
            10.0,
        );
        fresh.drain();
        drop(fresh);
        assert_eq!(files(&old.id), before, "the old world's files untouched");
        let listed = list(&root).into_iter().find(|s| s.id == old.id).unwrap();
        let reopened = WorldSave::open(root.clone(), listed);
        assert_eq!(reopened.edits.for_cell(77), &[(200, Material::Air)]);
        assert!(reopened.edits.for_cell(78).is_empty());
        assert_eq!(
            reopened.pose.map(|p| p.position),
            Some(Vec3::new(4279.3, 2305.0, 112.1))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A new world is made with its identity, written before its world file,
    /// naming this build's versions; the list reads it back
    /// (`world-persistence` 2.1).
    #[test]
    fn a_new_world_is_made_with_its_identity() {
        let root = temporary("identity");
        let slot = create(&root, "Named", 4242).unwrap();
        assert_eq!(slot.identity, Some(Identity::new(4242)));
        let listed = list(&root);
        assert_eq!(listed[0].identity, Some(Identity::new(4242)));
        assert_eq!(refusal(&listed[0]), None);
        assert_eq!(
            generator_of(&listed[0]),
            pbd_core::terrain::GENERATOR_VERSION,
            "made on this build's generator"
        );
        let save = WorldSave::open(root.clone(), listed[0].clone());
        assert_eq!(save.identity, Identity::new(4242));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A slot from before identities gains one the first time it is opened:
    /// generator 4, topology 1. One with only the old hash-keyed log is
    /// recorded as keyed by the hash first, and as exactly keyed once the
    /// open has migrated it (`world/persistence`: "A save from before
    /// identities").
    #[test]
    fn a_world_from_before_identities_gains_one_when_opened() {
        use pbd_core::cell_key::{self, Address};
        let root = temporary("legacy-identity");
        let slot = create(&root, "Before", 4242).unwrap();
        let directory = root.join(&slot.id);
        std::fs::remove_file(directory.join(IDENTITY)).unwrap();
        let cell = Address {
            face: 3,
            level: 11,
            i: 12,
            j: 34,
        };
        std::fs::write(
            directory.join(migrate::LEGACY_LOG),
            format!("{} 150 0\n", cell_key::old_hash(cell)),
        )
        .unwrap();
        let listed = list(&root);
        assert_eq!(listed[0].identity, None, "none yet");
        assert_eq!(refusal(&listed[0]), None, "and it opens");
        let save = WorldSave::open(root.clone(), listed[0].clone());
        let written = read_identity(&directory).expect("written on open");
        assert_eq!(written, Identity::legacy(4242, KEY_VERSION));
        assert_eq!(save.identity, written);
        assert_eq!(written.generator, 4);
        assert_eq!(written.topology, 1);
        assert_eq!(generator_of(&listed[0]), 4, "made on version 4");
        assert_eq!(generator_of(&list(&root)[0]), 4, "and it stays so");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A world whose identity names a version this build lacks is refused
    /// with the version named, and is never opened: its identity file is
    /// left as it was.
    #[test]
    fn a_world_of_a_version_this_build_lacks_is_refused_by_name() {
        let root = temporary("future");
        let slot = create(&root, "Future", 4242).unwrap();
        let directory = root.join(&slot.id);
        let mut future = Identity::new(4242);
        future.generator = 99;
        std::fs::write(directory.join(IDENTITY), future.to_ron()).unwrap();
        let listed = list(&root);
        let why = refusal(&listed[0]).expect("refused");
        assert!(why.contains("generator version 99"), "{why}");
        assert_eq!(read_identity(&directory), Some(future));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// "A newer save in an older build": a record of a kind this build has
    /// never heard of is held as its text, and after a dig and a quit it is
    /// still in the log byte for byte, and read back the same (task 3.1).
    #[test]
    fn a_record_of_an_unknown_kind_survives_a_dig_and_a_quit_byte_for_byte() {
        let root = temporary("unknown-record");
        let slot = create(&root, "Landmarks", 21).unwrap();
        let landmark =
            r#"rec @c landmark 9 4 Landmark(name: "Old Tower", keeps: {"bell": [1, 2]})"#;
        std::fs::write(root.join(&slot.id).join(LOG), format!("{landmark}\n")).unwrap();
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Dirt), 1);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            let held = save
                .records
                .get("landmark", 9)
                .expect("held, not understood");
            assert_eq!(held.schema, 4);
            assert!(save.accept(
                Edit {
                    cell: 77,
                    layer: 200,
                    material: Material::Air,
                },
                None,
                &carried
            ));
            save.drain();
        }
        let text = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
        assert_eq!(text.lines().next(), Some(landmark), "byte for byte");
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(
            reopened
                .records
                .get("landmark", 9)
                .map(|r| r.line(&Author::Creation)),
            Some(format!("{landmark}\n"))
        );
        assert_eq!(reopened.edits.for_cell(77), &[(200, Material::Air)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `crop-water` design 7, task 1.5: a save written before crops needed
    /// water opens with every crop at its stage, watered to the migrated
    /// level and alive a day on; the first open writes one `crop_water` line
    /// and no plot line; the old plot lines read back byte for byte.
    #[test]
    fn a_save_from_before_crop_water_opens_with_its_crops_alive_and_watered() {
        use pbd_core::farming::water::{CROP_WATER_KIND, HOUR_S};
        use pbd_core::farming::{Climate, FarmSettings, PLOT_KIND, Plot, Soil, Stage};
        let root = temporary("crop-water-old");
        let slot = create(&root, "Old farm", 31).unwrap();
        // Plot lines as a build before `crop-water` wrote them: a wheat field
        // sown at 0, and a turnip sown at 28000 s and watered under the old rule.
        let old_lines = [
            (5u64, "(layer:60,crop:Some(\"wheat\"),planted_s:0.0)"),
            (
                6u64,
                "(layer:61,crop:Some(\"turnip\"),planted_s:28000.0,watered_s:Some(28500.0))",
            ),
        ];
        let log: String = old_lines
            .iter()
            .map(|(id, body)| {
                StoredRecord {
                    kind: PLOT_KIND.into(),
                    id: *id,
                    schema: 1,
                    body: (*body).into(),
                }
                .line(&Author::Player(0))
            })
            .collect();
        std::fs::write(root.join(&slot.id).join(LOG), &log).unwrap();
        let farm = FarmSettings::default();
        let opened_at = 30_000.0;
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert_eq!(save.crop_water_since(), None);
            assert_eq!(save.open_crop_water(opened_at), Some(opened_at));
            assert_eq!(
                save.open_crop_water(opened_at + 5.0),
                Some(opened_at),
                "once"
            );
            for (id, _) in old_lines {
                let plot: Plot = save.records.get(PLOT_KIND, id).unwrap().read().unwrap();
                let soil = Soil {
                    climate: Some(Climate::Temperate),
                    since_s: save.crop_water_since(),
                };
                let old = Soil {
                    since_s: None,
                    ..soil
                };
                let now = plot.growth(&farm, soil, opened_at).unwrap();
                let before = plot.growth(&farm, old, opened_at).unwrap();
                assert_eq!(now.stage, before.stage, "plot {id} at its stage");
                assert_eq!(now.progress, before.progress);
                assert!((now.moisture - farm.water.migrated_moisture).abs() < 1e-6);
                assert_eq!(now.hours_left, None, "watered, not dry");
                let a_day_on = opened_at + 24.0 * HOUR_S;
                assert_ne!(plot.stage(&farm, soil, a_day_on), Some(Stage::Withered));
            }
            let turnip: Plot = save.records.get(PLOT_KIND, 6).unwrap().read().unwrap();
            let soil = Soil {
                climate: Some(Climate::Temperate),
                since_s: Some(opened_at),
            };
            assert_eq!(turnip.stage(&farm, soil, opened_at), Some(Stage::Sprout));
            save.drain();
        }
        let text = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
        assert!(text.starts_with(&log), "the old lines are untouched");
        let added: Vec<&str> = text[log.len()..].lines().collect();
        assert_eq!(added.len(), 1, "one line: {added:?}");
        assert!(added[0].contains(CROP_WATER_KIND) && added[0].contains("@c"));
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(reopened.crop_water_since(), Some(opened_at));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `crop-water` design 6, task 2.1: the world process's step rains on
    /// the plots in the loaded area, one line each as the world's
    /// (`@wcropwater:plot/<cell>`), leaves a plot out of it alone, and
    /// writes nothing for a dry hour on a growing crop (drying is derived).
    #[test]
    fn the_crop_water_step_rains_on_loaded_plots_as_the_world() {
        use pbd_core::farming::{Climate, Crop, FarmSettings, PLOT_KIND, PLOT_SCHEMA, Plot, Soil};
        let root = temporary("crop-water-step");
        let slot = create(&root, "Rainy farm", 32).unwrap();
        let farm = FarmSettings::default();
        let mut save = WorldSave::open(root.clone(), slot.clone());
        save.open_crop_water(0.0).unwrap();
        for cell in [7u64, 8] {
            let plot = Plot::sown(60, Crop::WHEAT, 10.0);
            save.store(
                &Author::Player(0),
                vec![StoredRecord::of(PLOT_KIND, cell, PLOT_SCHEMA, &plot)],
            )
            .unwrap();
        }
        let soil = Soil {
            climate: Some(Climate::Temperate),
            since_s: Some(0.0),
        };
        let place = |rain: f32| move |cell: u32, _| (cell == 7).then_some((soil, rain));
        assert_eq!(
            save.step_crop_water(&farm, 200.0, 1.0, place(0.0)),
            0,
            "dry hour"
        );
        assert_eq!(save.step_crop_water(&farm, 320.0, 1.0, place(1.0)), 1);
        let read = |save: &WorldSave, cell| -> Plot {
            save.records.get(PLOT_KIND, cell).unwrap().read().unwrap()
        };
        let wet = read(&save, 7);
        let m = wet.moisture.unwrap();
        let expect = Plot::sown(60, Crop::WHEAT, 10.0)
            .watered(&farm, soil, farm.water.rain_adds(1.0, 1.0), 320.0)
            .unwrap();
        assert_eq!(wet, expect);
        assert!(m > 0.4);
        assert_eq!(read(&save, 8).moisture, None, "not loaded: no rain");
        save.drain();
        drop(save);
        let text = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
        assert!(text.contains("@wcropwater:plot/7"), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Records a world stores come back from the disk, the last value for
    /// each key; a log from before authors replays as it always did and is
    /// the player's; a torn record line at the end costs that line alone
    /// (task 3.2).
    /// A plot planted with the hands: the record and the slots come back
    /// together, and the identity names the kind. An old log beside it
    /// (lines written before goods) still reads as it did.
    #[test]
    fn a_record_stored_with_the_hands_comes_back_with_them() {
        use pbd_core::farming::{Crop, PLOT_KIND, PLOT_SCHEMA, Plot};
        use pbd_core::goods::Good;
        let root = temporary("handed");
        let slot = create(&root, "Handed", 23).unwrap();
        let old = "77 200 0\n";
        std::fs::write(root.join(&slot.id).join(LOG), old).unwrap();
        let mut slots = pbd_core::inventory::Slots::new();
        slots.give(Item::Good(Good::WHEAT_SEED), 3);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            let plot = StoredRecord::of(
                PLOT_KIND,
                5,
                PLOT_SCHEMA,
                &Plot::sown(60, Crop::WHEAT, 10.0),
            );
            assert!(save.store_with_hands(plot, PLOT_SCHEMA, &slots));
            save.drain();
        }
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        let plot: Plot = reopened.records.get(PLOT_KIND, 5).unwrap().read().unwrap();
        assert_eq!(plot.crop(), Some(Crop::WHEAT));
        assert_eq!(reopened.carried, Some(slots));
        assert_eq!(reopened.edits.for_cell(77), &[(200, Material::Air)]);
        assert_eq!(reopened.identity.records.get(PLOT_KIND), Some(&PLOT_SCHEMA));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn records_come_back_and_a_torn_record_line_costs_only_itself() {
        let root = temporary("records");
        let slot = create(&root, "Records", 22).unwrap();
        let old = "77 200 0\n78 150 0\n";
        std::fs::write(root.join(&slot.id).join(LOG), old).unwrap();
        let site = |id, name: &str| StoredRecord {
            kind: "site".into(),
            id,
            schema: 1,
            body: format!("(name:\"{name}\")"),
        };
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(
                save.yields.has_cell(77) && save.yields.has_cell(78),
                "the player's"
            );
            assert!(
                save.store(
                    &Author::Creation,
                    vec![site(1, "Holbrook"), site(2, "Corford")]
                )
                .is_some()
            );
            assert!(
                save.store(&Author::Creation, vec![site(2, "Cormouth")])
                    .is_some()
            );
            save.drain();
        }
        let path = root.join(&slot.id).join(LOG);
        let mut text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(old), "the old lines are untouched");
        text.push_str("rec @c site 3 1 (name:\"Ash");
        std::fs::write(&path, &text).unwrap();
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        let names: Vec<String> = reopened
            .records
            .of_kind("site")
            .map(|r| r.body.clone())
            .collect();
        assert_eq!(names, vec!["(name:\"Holbrook\")", "(name:\"Cormouth\")"]);
        assert_eq!(reopened.edits.for_cell(78), &[(150, Material::Air)]);
        assert!(!reopened.yields.has_cell(1), "records are not cells");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// "The world yields to the player": a proposal touching a cell the
    /// player dug is refused whole and writes nothing; one that does not is
    /// journaled under its process, and a reload has it, not as the
    /// player's (task 3.3).
    #[test]
    fn a_world_proposal_on_the_players_work_is_refused_and_writes_nothing() {
        let root = temporary("yield");
        let slot = create(&root, "Yield", 23).unwrap();
        let dig = |cell| Edit {
            cell,
            layer: 100,
            material: Material::Air,
        };
        let process = Author::World {
            process: "test".into(),
            kind: "building".into(),
            id: 40,
        };
        let house = |state: u8| StoredRecord {
            kind: "building".into(),
            id: 40,
            schema: 1,
            body: format!("(state:{state},door:0)"),
        };
        let mut carried = Slots::new();
        carried.give(Item::Block(Material::Dirt), 1);
        {
            let mut save = WorldSave::open(root.clone(), slot.clone());
            assert!(save.store(&Author::Creation, vec![house(0)]).is_some());
            assert!(save.accept(dig(5), None, &carried));
            save.drain();
            let before = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
            let refused = save.propose(
                &process,
                Proposal {
                    edits: vec![dig(6), dig(5)],
                    records: vec![house(1)],
                },
            );
            assert_eq!(refused, Err(Refusal::Cell(5)));
            save.drain();
            let after = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
            assert_eq!(before, after, "nothing of it written");
            assert!(save.edits.for_cell(6).is_empty(), "nor applied");
            let taken = save.propose(
                &process,
                Proposal {
                    edits: vec![dig(6)],
                    records: vec![house(1)],
                },
            );
            assert!(matches!(taken, Ok(Some(_))), "{taken:?}");
            save.drain();
        }
        let text = std::fs::read_to_string(root.join(&slot.id).join(LOG)).unwrap();
        assert!(text.contains("@wtest:building/40 6 100 0\n"), "{text}");
        let reopened = WorldSave::open(root.clone(), list(&root)[0].clone());
        assert_eq!(reopened.edits.for_cell(6), &[(100, Material::Air)]);
        assert!(
            !reopened.yields.has_cell(6),
            "the world's dig is not the player's"
        );
        assert!(reopened.yields.has_cell(5));
        assert_eq!(
            reopened
                .records
                .get("building", 40)
                .map(|r| r.body.as_str()),
            Some("(state:1,door:0)")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
