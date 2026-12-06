//! The server: the one authority over a shared world (`multiplayer` design
//! 4 and 5, task 4.1).
//!
//! It holds every player's slots and decides every change; the world's
//! edits, their order and the journal are its [`Store`]'s (design 18): a
//! dedicated server's own ([`MemoryStore`], then its save), single player's
//! the save it already has. A client sends what its player tried
//! ([`ToServer::Request`]); the server decides it with the same core rule a
//! client predicts with (`pbd_core::accept`), has the store number it in its
//! region (`net::ledger`) and make it durable, and only then
//! answers [`ToClient::Accepted`] and sends the change to every player, the
//! requester included, in that order. A refusal carries no undo: the
//! requester is sent the cell's layers and its own slots again (design 15.3).
//!
//! A world with crew missions (`coop-missions` design 1 and 2) has them
//! counted here: every accepted edit is counted for its author into the
//! world's one crew record, which the store journals after the edit
//! ([`Server::set_crew`]).
//!
//! It is plain data and a [`Server::handle`] and [`Server::tick`] pair, so a
//! test drives it with no thread or socket, single player runs it in process
//! and a dedicated server runs it on its own thread at [`TICK_S`].

use glam::Vec3;
use pbd_core::accept::{self, Ask, Hands, Refused};
use pbd_core::column::{self, Column};
use pbd_core::drops::ItemDrop;
use pbd_core::edits::{Edit, Edits};
use pbd_core::inventory::{Item, Slots};
use pbd_core::missions::crew::{CrewChain, CrewProgress, Hand};
use pbd_core::missions::{Happened, Kind, item_code};
use pbd_core::net::ledger::CatchUp;
use pbd_core::net::ledger::{Ledger, Sequenced};
use pbd_core::net::protocol::{
    Change, JoinRefusal, Refusal, Request, ToClient, ToServer, Versions, agree,
};
use pbd_core::planet_gen::TerrainConfig;
use pbd_core::records::{Author, Record, Records};
use pbd_core::terrain::Material;
use pbd_core::worms::{self, WormField};
use std::collections::BTreeMap;

/// The server's tick, s: 20 a second (design 5).
pub const TICK_S: f64 = 1.0 / 20.0;
/// How often the clock is sent, s (design 15.8).
pub const CLOCK_EVERY_S: f64 = 5.0;
/// The longest chat line, in characters (design 31).
pub const CHAT_MAX_CHARS: usize = 200;
/// The least time between one player's chat lines, s (design 31).
pub const CHAT_EVERY_S: f64 = 0.5;

/// A chat line as the server passes it on (design 31): control characters
/// gone, runs of white space closed to one space, trimmed, cut to
/// [`CHAT_MAX_CHARS`]. `None` if nothing is left.
pub fn clean_chat(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let joined = words.join(" ");
    let line: String = joined
        .chars()
        .filter(|c| !c.is_control())
        .take(CHAT_MAX_CHARS)
        .collect();
    let line = line.trim().to_string();
    (!line.is_empty()).then_some(line)
}
/// How often one region's digest is sent to every player, s (design 29).
pub const DIGEST_EVERY_S: f64 = 2.0;
/// Players at most (design 14.2).
pub const MAX_PLAYERS: usize = 8;

/// The world's edits, their order, and where an accepted change is made
/// durable. The server answers a change as accepted only after
/// [`Store::commit`] has taken it (design 4, "the durability rule does not
/// move").
/// One setting of a mill a player asks to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MillSetting {
    Sluice(bool),
    Facing(u8),
    Clutch(bool),
}

pub trait Store {
    fn edits(&self) -> &Edits;
    fn ledger(&self) -> &Ledger;
    /// Take one accepted edit by `author`, with the author's slots after it:
    /// set it in the edits, number it in its region and journal it. `None`
    /// refuses it, changing nothing, and the server refuses the request.
    fn commit(&mut self, author: &Author, edit: Edit, carried: &Slots) -> Option<Sequenced>;
    /// Take one edit the world made (`falling-sand`: a fall), journaled
    /// under `author` with no player's slots. `None` refuses it.
    fn commit_world(&mut self, author: &Author, edit: Edit) -> Option<Sequenced> {
        self.commit(author, edit, &Slots::new())
    }
    /// The drop the next [`Store::commit`] writes on its line, for `item`
    /// floating out of `cell`'s `layer` (design 23): the app's own, made
    /// before it asked, for the host's player; one the store makes now,
    /// named by its next id, for a remote player. `None` writes no drop.
    fn floating(
        &mut self,
        author: &Author,
        item: Item,
        cell: u32,
        layer: u16,
        made_s: f64,
    ) -> Option<ItemDrop>;
    /// Journal a player's slots after a move in the pack. `false` refuses
    /// it (design 19).
    fn commit_pack(&mut self, author: &Author, carried: &Slots) -> bool;
    /// A drop the world holds now, by id.
    fn drop(&self, id: u64) -> Option<ItemDrop>;
    /// Journal a pickup: `left` remain on drop `id` (none: it is gone), the
    /// rest went into `carried`. `false` refuses it.
    fn commit_pick(&mut self, author: &Author, id: u64, left: u16, carried: &Slots) -> bool;
    /// Journal a toss (design 25): a drop of `stack` at `at` (the body's
    /// frame), made at `made_s`, named by the store's next id, and the
    /// author's slots after it. `None` refuses it.
    fn commit_toss(
        &mut self,
        author: &Author,
        stack: pbd_core::inventory::Stack,
        at: glam::DVec3,
        made_s: f64,
        carried: &Slots,
    ) -> Option<ItemDrop>;
    /// Journal a world record `author`'s deed changed: the crew's progress
    /// (`coop-missions` design 1). `false` refuses it.
    fn commit_record(&mut self, author: &Author, record: Record) -> bool;
    /// A world record as the store holds it now (design 26).
    fn record(&self, kind: &str, id: u64) -> Option<Record>;
    /// Every world record of `kind` the store holds now, in id order: the
    /// towns' plans, for town land (`town-growth` design 13).
    fn records_of(&self, kind: &str) -> Vec<Record>;
    /// Journal a record a player's deed changed with their slots after it
    /// (design 26). `false` refuses it.
    fn commit_record_with_hands(
        &mut self,
        author: &Author,
        record: Record,
        carried: &Slots,
    ) -> bool;
}

/// A pack or pickup a [`MemoryStore`] journaled: the author, the drop and
/// what was left on it for a pickup, and the slots after.
pub type HandsEntry = (Author, Option<(u64, u16)>, Slots);

/// A store in memory: tests, and a world with no disk behind it.
#[derive(Clone, Debug, Default)]
pub struct MemoryStore {
    pub edits: Edits,
    pub ledger: Ledger,
    /// Every commit, in order.
    pub entries: Vec<(Author, Sequenced, Slots)>,
    /// The live drops, by id.
    pub drops: BTreeMap<u64, ItemDrop>,
    /// Every pack and pickup journaled, in order: the author, the drop and
    /// what was left on it for a pickup, and the slots after.
    pub hands: Vec<HandsEntry>,
    /// Every record journaled, by kind and id: its last value.
    pub records: Records,
    /// Refuse everything from here on, as a failed writer does.
    pub failed: bool,
    /// The drop the next commit writes (design 23).
    pub floating: Option<ItemDrop>,
}

impl MemoryStore {
    pub fn new(edits: Edits) -> Self {
        Self {
            ledger: Ledger::of(&edits),
            edits,
            ..Self::default()
        }
    }
}

impl Store for MemoryStore {
    fn edits(&self) -> &Edits {
        &self.edits
    }
    fn ledger(&self) -> &Ledger {
        &self.ledger
    }
    fn commit(&mut self, author: &Author, edit: Edit, carried: &Slots) -> Option<Sequenced> {
        if self.failed {
            return None;
        }
        self.edits.set(edit);
        let sequenced = self.ledger.accept(edit, &self.edits);
        self.entries
            .push((author.clone(), sequenced, carried.clone()));
        if let Some(drop) = self.floating.take() {
            self.drops.insert(drop.id, drop);
        }
        Some(sequenced)
    }
    fn floating(
        &mut self,
        _author: &Author,
        item: Item,
        cell: u32,
        layer: u16,
        made_s: f64,
    ) -> Option<ItemDrop> {
        // In memory there is no planet: the cell's direction, as far out as
        // the layer's number, is enough to tell drops apart.
        let direction = pbd_core::cell_key::key_direction(cell)?.as_dvec3();
        let id = self.drops.keys().next_back().map_or(0, |id| id + 1);
        let drop = ItemDrop {
            id,
            item,
            count: 1,
            position: direction * f64::from(layer),
            made_s,
        };
        self.floating = Some(drop);
        Some(drop)
    }
    fn commit_pack(&mut self, author: &Author, carried: &Slots) -> bool {
        if self.failed {
            return false;
        }
        self.hands.push((author.clone(), None, carried.clone()));
        true
    }
    fn drop(&self, id: u64) -> Option<ItemDrop> {
        self.drops.get(&id).copied()
    }
    fn commit_pick(&mut self, author: &Author, id: u64, left: u16, carried: &Slots) -> bool {
        if self.failed {
            return false;
        }
        if left == 0 {
            self.drops.remove(&id);
        } else if let Some(drop) = self.drops.get_mut(&id) {
            drop.count = left;
        }
        self.hands
            .push((author.clone(), Some((id, left)), carried.clone()));
        true
    }
    fn commit_record(&mut self, _author: &Author, record: Record) -> bool {
        if self.failed {
            return false;
        }
        self.records.put(record);
        true
    }
    fn record(&self, kind: &str, id: u64) -> Option<Record> {
        self.records.get(kind, id).cloned()
    }
    fn records_of(&self, kind: &str) -> Vec<Record> {
        self.records.of_kind(kind).cloned().collect()
    }
    fn commit_record_with_hands(
        &mut self,
        author: &Author,
        record: Record,
        carried: &Slots,
    ) -> bool {
        if self.failed {
            return false;
        }
        self.records.put(record);
        self.hands.push((author.clone(), None, carried.clone()));
        true
    }
    fn commit_toss(
        &mut self,
        author: &Author,
        stack: pbd_core::inventory::Stack,
        at: glam::DVec3,
        made_s: f64,
        carried: &Slots,
    ) -> Option<ItemDrop> {
        if self.failed {
            return None;
        }
        let id = self.drops.keys().next_back().map_or(0, |id| id + 1);
        let drop = ItemDrop {
            id,
            item: stack.item,
            count: stack.count,
            position: pbd_core::drops::scattered(at, id),
            made_s,
        };
        self.drops.insert(id, drop);
        self.hands.push((author.clone(), None, carried.clone()));
        Some(drop)
    }
}

/// An accepted edit, as the server decided it.
#[derive(Clone, Debug, PartialEq)]
pub struct Decided {
    pub sequenced: Sequenced,
    /// The player's slots after it.
    pub slots: Slots,
    /// What floats out at the cell: a drop (a region record, task 8.2).
    pub floats: Option<Item>,
    /// The sand the edit let fall (`falling-sand`), each write journaled
    /// and broadcast after the edit, for the tier to apply.
    pub falls: Vec<Edit>,
}

/// Who a message is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// One player.
    Player(u32),
    /// A connection that has not joined (its refusal).
    Connection(u64),
}

/// The world as the server holds it: what a column is made from.
pub struct World {
    pub terrain: TerrainConfig,
    pub worms: WormField,
    /// The versions a joining build must agree with.
    pub versions: Versions,
}

/// One joined player.
#[derive(Clone, Debug)]
pub struct Player {
    pub name: String,
    pub slots: Slots,
    /// The world time they joined at, s: a crew `each` waits for them
    /// until they have been in for its grace time.
    pub joined_s: f64,
    /// Their survival bars in a Survival world, `None` in Explorer
    /// ([`survival`], `survival-mode` task 4.1).
    pub vitals: Option<pbd_core::survival::Vitals>,
    /// Seconds of play since the vitals were last journaled.
    pub since_vitals_s: f32,
    /// Where they were last seen (design 24), and the server's clock then.
    pub pose: Option<pbd_core::net::protocol::Pose>,
    pub pose_s: f64,
    /// Their own character (`player-character` 4.3), once sent.
    pub look: Option<pbd_core::townsfolk::look::Look>,
    /// The server's clock at their last chat line (design 31).
    pub chat_s: Option<f64>,
}

/// A failed cheat check (design 30): what was seen, and the limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flagged {
    /// Moved this fast, m/s, past the limit.
    Speed { mps: f64, limit: f32 },
    /// Reached this far, m, past the limit.
    Reach { m: f64, limit: f32 },
}

/// The cheat checks a dedicated server runs (design 30), each off unless
/// set. The in-process server never sets them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cheats {
    /// The fastest a player may move between poses, m/s.
    pub max_speed_mps: Option<f32>,
    /// The farthest a request's target may be from the player, m.
    pub reach_m: Option<f32>,
}

/// A world's crew missions as the server counts them: the chain and the
/// world's one record of its progress.
#[derive(Clone, Debug)]
pub struct Crew {
    pub chain: CrewChain,
    pub progress: CrewProgress,
}

pub struct Server {
    world: World,
    /// By number; iterated in number order, so a broadcast's order is fixed.
    players: BTreeMap<u32, Player>,
    /// Players' install keys to their numbers, kept across leaving.
    known: Vec<([u8; 16], u32)>,
    /// The slots a player left with, by number, given back on a rejoin
    /// while this server runs (design 22; the save keeps them with design
    /// 10's player record).
    away: BTreeMap<u32, Slots>,
    clock_s: f64,
    since_clock_s: f64,
    outbox: Vec<(To, ToClient)>,
    /// The crew missions counted, when the world has them.
    crew: Option<Crew>,
    /// Farming's tuning, for harvests (design 26).
    farm: pbd_core::farming::FarmSettings,
    /// Sips in a full water bucket, for its share used by a watering
    /// (`crop-water` design 4; `survival.ron`'s `drinks.bucket.sips`).
    bucket_sips: u8,
    /// Where the digest rotation is: the next region after this one
    /// (design 29).
    digest_after: Option<u32>,
    /// The cheat checks this server runs (design 30).
    cheats: Cheats,
    /// Each power network's share as last published (`early-power` design
    /// 13.9). Derived, never saved.
    power: pbd_core::power::Shares,
    /// The host's rail records as last published, by kind and id
    /// (`land-transport` design 33). Derived, never saved.
    rail: std::collections::BTreeMap<(String, u64), Record>,
    /// Every failed check, in order: the player and what was seen.
    pub flagged: Vec<(u32, Flagged)>,
    /// The worms round the last column asked for, gathered once for a
    /// region [`WORM_REGION_M`] wide (survival run 11: gathering them for
    /// every column was 7-8 ms of each dig). Derived, never saved.
    worm_region: std::sync::Mutex<Option<(Vec3, std::sync::Arc<worms::Worms>)>>,
}

/// How far round its centre a column's gathered worms serve, m: a column
/// within this of the centre reads the same worms a gather of its own would
/// (`a_region_gather_makes_the_same_columns`).
pub const WORM_REGION_M: f32 = 240.0;

impl Server {
    /// A server over `world`, at world time `clock_s`.
    pub fn new(world: World, clock_s: f64) -> Self {
        Self {
            world,
            players: BTreeMap::new(),
            known: Vec::new(),
            away: BTreeMap::new(),
            clock_s,
            since_clock_s: 0.0,
            outbox: Vec::new(),
            crew: None,
            farm: pbd_core::farming::FarmSettings::default(),
            bucket_sips: pbd_core::survival::SurvivalConfig::shipped()
                .drinks
                .bucket
                .sips,
            digest_after: None,
            cheats: Cheats::default(),
            power: pbd_core::power::Shares::new(),
            rail: std::collections::BTreeMap::new(),
            flagged: Vec::new(),
            worm_region: std::sync::Mutex::new(None),
        }
    }

    /// Send the next region's digest, in a fixed rotation over every region
    /// with an edit, to every player (design 29): the host's loop calls it
    /// every [`DIGEST_EVERY_S`]. The region sent, if any.
    pub fn send_digest(&mut self, store: &impl Store) -> Option<u32> {
        let regions = store.ledger().regions().regions();
        let next = regions
            .iter()
            .copied()
            .find(|r| self.digest_after.is_none_or(|after| *r > after))
            .or_else(|| regions.first().copied())?;
        self.digest_after = Some(next);
        let (seq, digest) = (store.ledger().seq(next), store.ledger().digest(next));
        self.broadcast(ToClient::Digest {
            region: next,
            seq,
            digest,
        });
        Some(next)
    }

    /// Run these cheat checks from here on (design 30): a dedicated
    /// server's flags. Never called for the in-process server.
    pub fn set_cheats(&mut self, cheats: Cheats) {
        self.cheats = cheats;
    }

    fn flag(&mut self, player: u32, seen: Flagged) {
        match seen {
            Flagged::Speed { mps, limit } => {
                eprintln!("CHEAT player {player}: moved {mps:.1} m/s, past {limit} m/s")
            }
            Flagged::Reach { m, limit } => {
                eprintln!("CHEAT player {player}: reached {m:.1} m, past {limit} m")
            }
        }
        self.flagged.push((player, seen));
    }

    /// Whether `target` (the body's frame, m) is within the reach check of
    /// `player`'s last pose. No check set, or no pose yet: within.
    fn within_reach(&mut self, player: u32, target: glam::DVec3) -> bool {
        let (Some(reach), Some(pose)) = (
            self.cheats.reach_m,
            self.players.get(&player).and_then(|p| p.pose),
        ) else {
            return true;
        };
        let d = (target - pose.at.pos).length();
        if d <= f64::from(reach) {
            return true;
        }
        self.flag(player, Flagged::Reach { m: d, limit: reach });
        false
    }

    /// Where a request acts, in the body's frame, if it acts somewhere.
    fn target_of(&self, store: &impl Store, request: &Request) -> Option<glam::DVec3> {
        let radius = f64::from(self.world.terrain.radius_m);
        let at_cell = |cell: u32, layer: Option<u16>| {
            let d = pbd_core::cell_key::key_direction(cell)?
                .as_dvec3()
                .normalize();
            let up = layer.map_or(0.0, |l| f64::from(column::layer_altitude(usize::from(l))));
            Some(d * (radius + up))
        };
        match *request {
            Request::Dig { cell, layer } | Request::Place { cell, layer, .. } => {
                at_cell(cell, Some(layer))
            }
            Request::Plant { cell, layer, .. } => at_cell(cell, Some(layer)),
            Request::Harvest { cell } | Request::Water { cell } => at_cell(cell, None),
            Request::DrawWater { cell, layer }
            | Request::Sluice { cell, layer, .. }
            | Request::Facing { cell, layer, .. }
            | Request::Clutch { cell, layer, .. }
            | Request::Order { cell, layer, .. }
            | Request::Lever { cell, layer, .. } => at_cell(cell, Some(layer)),
            Request::Pick { drop } => store.drop(drop).map(|d| d.position),
            Request::Toss { at_mm, .. } => {
                Some(glam::DVec3::new(at_mm[0] as f64, at_mm[1] as f64, at_mm[2] as f64) / 1000.0)
            }
            Request::Pack(_) | Request::Growth { .. } => None,
        }
    }

    /// Farming's tuning, as the world's config has it (design 26).
    pub fn set_farm(&mut self, farm: pbd_core::farming::FarmSettings) {
        self.farm = farm;
    }

    /// Sips in a full water bucket, as the world's survival rules have it.
    pub fn set_bucket_sips(&mut self, sips: u8) {
        self.bucket_sips = sips;
    }

    /// The world time this world took up the water rule (`crop-water`
    /// design 7): the `crop_water` record's, written now as the world's
    /// creation if the world has none, the first time it opens under the
    /// rule. `None` if the store refused it.
    pub fn open_crop_water(&mut self, store: &mut impl Store) -> Option<f64> {
        use pbd_core::farming::water::{CROP_WATER_ID, CROP_WATER_KIND, CROP_WATER_SCHEMA, Since};
        if let Some(since) = crop_water_since(store) {
            return Some(since);
        }
        let since = Since {
            since_s: self.clock_s,
        };
        let record = Record::of(CROP_WATER_KIND, CROP_WATER_ID, CROP_WATER_SCHEMA, &since);
        store
            .commit_record(&Author::Creation, record)
            .then_some(since.since_s)
    }

    /// What a plot on `cell` with its ground at `layer` is read with: its
    /// climate and the world's `crop_water` time (`crop-water` design 1, 7).
    fn soil(&self, store: &impl Store, cell: u32, layer: u16) -> pbd_core::farming::Soil {
        pbd_core::farming::Soil {
            climate: self.climate_of(cell, layer),
            since_s: crop_water_since(store),
        }
    }

    fn climate_of(&self, cell: u32, layer: u16) -> Option<pbd_core::farming::Climate> {
        self.place_of(cell, layer).and_then(|p| p.biome)
    }

    /// What grows on `cell` with its ground at `layer` (`crop-climate`):
    /// the one rule the planting check reads. `None` for a key no cell has.
    fn place_of(&self, cell: u32, layer: u16) -> Option<pbd_core::farming::Place> {
        pbd_core::cell_key::key_direction(cell).map(|d| {
            let height = column::layer_altitude(usize::from(layer)) + 1.0;
            pbd_core::farming::Place::at(&self.world.terrain, d, height)
        })
    }

    /// Count the crew chain `chain` from here on, from `progress` as the
    /// world's record holds it (`CrewProgress::from_records`).
    pub fn set_crew(&mut self, chain: CrewChain, progress: CrewProgress) {
        self.crew = Some(Crew { chain, progress });
    }

    pub fn crew(&self) -> Option<&Crew> {
        self.crew.as_ref()
    }

    /// The players in the world now, and when each joined.
    pub fn present(&self) -> Vec<Hand> {
        self.players
            .iter()
            .map(|(&player, p)| Hand {
                player,
                since_s: p.joined_s,
            })
            .collect()
    }

    /// Count `happened`, done by `player`, into the crew's record, and have
    /// the store journal the record when it moved. A record the store
    /// refuses leaves the crew's progress as it was.
    fn count_crew(&mut self, store: &mut impl Store, player: u32, happened: &Happened) {
        let present = self.present();
        let now_s = self.clock_s;
        let Some(crew) = self.crew.as_mut() else {
            return;
        };
        let before = crew.progress.clone();
        let step = crew
            .progress
            .count(&crew.chain, player, happened, &present, now_s);
        if step.changed && !store.commit_record(&Author::Player(player), crew.progress.record()) {
            crew.progress = before;
        }
    }

    /// A connection's first message: a [`ToServer::Hello`] joins it as a
    /// player, with `slots` if it is new (its saved slots otherwise, which
    /// the caller supplies from the player's record). Returns the player's
    /// number, or `None` with a [`ToClient::Rejected`] queued.
    pub fn join(&mut self, connection: u64, hello: &ToServer, slots: Slots) -> Option<u32> {
        let ToServer::Hello {
            versions,
            key,
            name,
        } = hello
        else {
            self.reject(connection, JoinRefusal::GameVersion);
            return None;
        };
        if let Err(reason) = agree(&self.world.versions, versions) {
            self.reject(connection, reason);
            return None;
        }
        let number = match self.known.iter().find(|(k, _)| k == key) {
            Some(&(_, n)) => n,
            None => {
                let n = self.known.len() as u32;
                self.known.push((*key, n));
                n
            }
        };
        if !self.players.contains_key(&number) && self.players.len() >= MAX_PLAYERS {
            self.reject(connection, JoinRefusal::Full);
            return None;
        }
        // A player already known keeps what they carry: still in (a game
        // restarted before its old connection closed), or away (design 22).
        let slots = match self.players.get(&number) {
            Some(player) => player.slots.clone(),
            None => self.away.remove(&number).unwrap_or(slots),
        };
        self.players.insert(
            number,
            Player {
                name: name.clone(),
                slots,
                joined_s: self.clock_s,
                vitals: None,
                since_vitals_s: 0.0,
                pose: None,
                pose_s: 0.0,
                look: None,
                chat_s: None,
            },
        );
        self.send(
            To::Player(number),
            ToClient::Welcome {
                player: number,
                clock_s: self.clock_s,
                seed: self.world.versions.world,
                generator: self.world.versions.generator,
                topology: self.world.versions.topology,
            },
        );
        self.send_slots(number);
        self.send_power(number);
        self.send_rail(number);
        // Everyone already in, as they chose to look (`player-character`).
        let looks: Vec<(u32, pbd_core::townsfolk::look::Look)> = self
            .players
            .iter()
            .filter(|(n, _)| **n != number)
            .filter_map(|(n, p)| p.look.map(|l| (*n, l)))
            .collect();
        for (player, look) in looks {
            self.send(To::Player(number), ToClient::Look { player, look });
        }
        Some(number)
    }

    /// Every region with an edit, sent whole to `player`, nearest to
    /// `near` first when it is given: what a joining player is sent until
    /// region subscription (task 6.3) sends only the regions near them
    /// (design 20).
    pub fn snapshot_all(&mut self, store: &impl Store, player: u32, near: Option<Vec3>) {
        let mut regions = store.ledger().regions().regions();
        if let Some(near) = near {
            let distance = |r: &u32| -> f32 {
                pbd_core::cell_key::region::address(*r, 0)
                    .or_else(|| pbd_core::cell_key::region::address(*r, 63 << 6))
                    .map(|a| pbd_core::cell_key::direction(a).distance(near))
                    .unwrap_or(f32::MAX)
            };
            regions.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        }
        for region in regions {
            let snap = store.ledger().snapshot(region, store.edits());
            self.send(
                To::Player(player),
                ToClient::Snapshot {
                    region,
                    seq: snap.seq,
                    bytes: snap.bytes,
                },
            );
        }
    }

    /// A player left.
    pub fn leave(&mut self, player: u32) -> Option<Player> {
        let left = self.players.remove(&player)?;
        self.away.insert(player, left.slots.clone());
        // Everyone still in stops drawing them (design 24).
        self.broadcast(ToClient::Gone { player });
        Some(left)
    }

    /// `player`'s own character (`player-character` 4.3): kept, and passed to
    /// every other player. A look the townsfolk cannot draw is ignored.
    pub fn look(&mut self, player: u32, look: pbd_core::townsfolk::look::Look) {
        if !pbd_core::townsfolk::character::valid(&look) {
            return;
        }
        let Some(p) = self.players.get_mut(&player) else {
            return;
        };
        p.look = Some(look);
        let others: Vec<u32> = self
            .players
            .keys()
            .copied()
            .filter(|&n| n != player)
            .collect();
        for to in others {
            self.send(To::Player(to), ToClient::Look { player, look });
        }
    }

    /// Where `player` is now (design 24): kept, and passed to every other
    /// player, never back to them. The host's own player's comes this way
    /// too, so the host is seen as any player is.
    pub fn presence(&mut self, player: u32, pose: pbd_core::net::protocol::Pose) {
        let now_s = self.clock_s;
        let Some(p) = self.players.get(&player) else {
            return;
        };
        if let (Some(max), Some(last)) = (self.cheats.max_speed_mps, p.pose) {
            let dt = (now_s - p.pose_s).max(TICK_S);
            let speed = (pose.at.pos - last.at.pos).length() / dt;
            if speed > f64::from(max) {
                self.flag(
                    player,
                    Flagged::Speed {
                        mps: speed,
                        limit: max,
                    },
                );
                return;
            }
        }
        let p = self.players.get_mut(&player).expect("checked");
        p.pose = Some(pose);
        p.pose_s = now_s;
        let others: Vec<u32> = self
            .players
            .keys()
            .copied()
            .filter(|&n| n != player)
            .collect();
        for to in others {
            self.send(To::Player(to), ToClient::Presence { player, pose });
        }
    }

    /// A chat line from `player` (design 31): cleaned and passed to
    /// everyone, the speaker too, in the server's order; one a player sends
    /// sooner than [`CHAT_EVERY_S`] after their last is dropped. Not
    /// journaled.
    pub fn chat(&mut self, player: u32, text: &str) {
        let now_s = self.clock_s;
        let Some(p) = self.players.get_mut(&player) else {
            return;
        };
        if p.chat_s.is_some_and(|last| now_s - last < CHAT_EVERY_S) {
            return;
        }
        let Some(text) = clean_chat(text) else {
            return;
        };
        p.chat_s = Some(now_s);
        self.broadcast(ToClient::Chat { from: player, text });
    }

    /// One message from a joined player.
    pub fn handle(&mut self, store: &mut impl Store, player: u32, message: ToServer) {
        if !self.players.contains_key(&player) {
            return;
        }
        match message {
            ToServer::Request { id, request } => {
                // What floats out becomes a drop record with task 8.2.
                let _ = self.request(store, player, id, request);
                // Taken or refused, the player's slots as the server holds
                // them: what a dig gave, or a prediction put back (design
                // 22, 15.3).
                self.send_slots(player);
            }
            ToServer::Resync { region } => {
                let snap = store.ledger().snapshot(region, store.edits());
                self.send(
                    To::Player(player),
                    ToClient::Snapshot {
                        region,
                        seq: snap.seq,
                        bytes: snap.bytes,
                    },
                );
            }
            ToServer::ResyncSince { region, since } => {
                // Only what changed after `since`, or the region whole when
                // the ledger no longer remembers that far or the whole is
                // smaller (`edit-deltas` design 3).
                let message = match store.ledger().catch_up(region, since, store.edits()) {
                    CatchUp::Delta { since, seq, bytes } => ToClient::Delta {
                        region,
                        since,
                        seq,
                        bytes,
                    },
                    CatchUp::Whole(snap) => ToClient::Snapshot {
                        region,
                        seq: snap.seq,
                        bytes: snap.bytes,
                    },
                };
                self.send(To::Player(player), message);
            }
            // Subscription, presence, transactions and chat come with their
            // tasks (6.3, 8.1, 8.5).
            ToServer::Presence { pose } => self.presence(player, pose),
            ToServer::Look { look } => self.look(player, look),
            ToServer::Chat { text } => self.chat(player, &text),
            _ => {}
        }
    }

    /// Advance the world by `dt_s`. The clock runs only while a player is
    /// on (design 11).
    pub fn tick(&mut self, dt_s: f64) {
        if self.players.is_empty() {
            return;
        }
        self.clock_s += dt_s;
        self.since_clock_s += dt_s;
        if self.since_clock_s >= CLOCK_EVERY_S {
            self.since_clock_s = 0.0;
            let clock_s = self.clock_s;
            self.broadcast(ToClient::Clock { clock_s });
        }
    }

    /// Whether anything is queued to send.
    pub fn has_outbox(&self) -> bool {
        !self.outbox.is_empty()
    }

    /// Everything queued to send, in order.
    pub fn drain(&mut self) -> Vec<(To, ToClient)> {
        std::mem::take(&mut self.outbox)
    }

    pub fn player(&self, player: u32) -> Option<&Player> {
        self.players.get(&player)
    }

    pub fn clock_s(&self) -> f64 {
        self.clock_s
    }

    /// The column a cell has now: generated from the seed, its worms and its
    /// edits, the same pure function a client's tier builds.
    pub fn column(&self, edits: &Edits, cell: u32) -> Option<Column> {
        let direction: Vec3 = pbd_core::cell_key::key_direction(cell)?;
        let near = self.worms_near(direction);
        Some(column::generate_edited(
            &near,
            &self.world.worms,
            &self.world.terrain,
            direction,
            edits.for_cell(cell),
        ))
    }

    /// The worms a column at `direction` is carved by: the region's while it
    /// lies within half the region's width of its centre, else gathered for
    /// the column alone. The region is gathered off the frame by the host
    /// ([`Server::set_worm_region`]) and never here: a region's gather is
    /// several times a column's.
    fn worms_near(&self, direction: Vec3) -> std::sync::Arc<worms::Worms> {
        let terrain = &self.world.terrain;
        let serves = (0.5 * WORM_REGION_M / terrain.radius_m).cos();
        if let Some((centre, worms)) = self.region().as_ref()
            && centre.dot(direction) >= serves
        {
            return worms.clone();
        }
        std::sync::Arc::new(worms::gather(&self.world.worms, terrain, direction, 0.0))
    }

    fn region(&self) -> std::sync::MutexGuard<'_, Option<(Vec3, std::sync::Arc<worms::Worms>)>> {
        self.worm_region
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Whether the worm region is gathered round a centre that still serves
    /// a player at `direction` with room to dig about: within a quarter of
    /// the region's width. A host gathers a new one when it does not.
    pub fn worm_region_near(&self, direction: Vec3) -> bool {
        let near = (0.25 * WORM_REGION_M / self.world.terrain.radius_m).cos();
        self.region()
            .as_ref()
            .is_some_and(|(centre, _)| centre.dot(direction) >= near)
    }

    /// The worms gathered for [`WORM_REGION_M`] round `centre` (a unit
    /// direction), with this server's worm field and terrain: what the host
    /// gathered off the frame. Refused, and `false`, when `field` is not
    /// this server's.
    pub fn set_worm_region(&self, centre: Vec3, field: &WormField, worms: worms::Worms) -> bool {
        if *field != self.world.worms {
            return false;
        }
        *self.region() = Some((centre, std::sync::Arc::new(worms)));
        true
    }

    fn request(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        request: Request,
    ) -> Result<Decided, Refusal> {
        if let Some(target) = self.target_of(store, &request)
            && !self.within_reach(player, target)
        {
            return Err(self.refuse_hands(player, id, Refusal::Cheat));
        }
        let (cell, layer, material, hands, slot) = match request {
            Request::Dig { cell, layer } => (cell, layer, Material::Air, Hands::Take, None),
            Request::Place { cell, layer, slot } => {
                let held = self.players[&player].slots.get(usize::from(slot));
                match held.map(|stack| stack.item) {
                    Some(Item::Block(material)) => {
                        (cell, layer, material, Hands::Spend, Some(slot))
                    }
                    _ => return Err(self.refuse(store, player, id, cell, Refusal::EmptySlot)),
                }
            }
            Request::Pack(mv) => {
                let slots = self.players[&player].slots.clone();
                return self
                    .pack(store, player, id, mv, slots)
                    .map(|slots| Decided {
                        sequenced: Sequenced {
                            region: pbd_core::net::ledger::NO_REGION,
                            seq: 0,
                            edit: Edit {
                                cell: 0,
                                layer: 0,
                                material: Material::Air,
                            },
                        },
                        slots,
                        floats: None,
                        falls: Vec::new(),
                    });
            }
            Request::Plant { cell, layer, slot } => {
                let slots = self.players[&player].slots.clone();
                let made_s = self.clock_s;
                return self
                    .plant(
                        store,
                        player,
                        id,
                        (cell, layer, usize::from(slot)),
                        made_s,
                        slots,
                    )
                    .map(no_edit);
            }
            Request::Harvest { cell } => {
                let slots = self.players[&player].slots.clone();
                let made_s = self.clock_s;
                return self
                    .harvest(store, player, id, cell, made_s, slots)
                    .map(no_edit);
            }
            Request::Water { cell } => {
                let slots = self.players[&player].slots.clone();
                let made_s = self.clock_s;
                return self
                    .water(store, player, id, cell, made_s, slots)
                    .map(no_edit);
            }
            Request::DrawWater { cell, layer } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .draw_water(store, player, id, (cell, layer), slots)
                    .map(no_edit);
            }
            Request::Sluice { cell, layer, open } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .sluice(store, player, id, (cell, layer), open)
                    .map(|()| no_edit(slots));
            }
            Request::Order {
                cell,
                layer,
                recipe,
            } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .order(store, player, id, (cell, layer), recipe)
                    .map(|()| no_edit(slots));
            }
            Request::Lever { cell, layer, on } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .lever(store, player, id, (cell, layer), on)
                    .map(|()| no_edit(slots));
            }
            Request::Facing {
                cell,
                layer,
                facing,
            } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .mill_setting(
                        store,
                        player,
                        id,
                        (cell, layer),
                        MillSetting::Facing(facing),
                    )
                    .map(|()| no_edit(slots));
            }
            Request::Clutch { cell, layer, shaft } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .mill_setting(store, player, id, (cell, layer), MillSetting::Clutch(shaft))
                    .map(|()| no_edit(slots));
            }
            Request::Growth {
                town,
                node,
                act,
                arg,
            } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .growth(store, player, id, (town, node, act, arg), slots)
                    .map(no_edit);
            }
            Request::Toss { slot, count, at_mm } => {
                let slots = self.players[&player].slots.clone();
                let at =
                    glam::DVec3::new(at_mm[0] as f64, at_mm[1] as f64, at_mm[2] as f64) / 1000.0;
                let made_s = self.clock_s;
                return self
                    .toss(
                        store,
                        player,
                        id,
                        (usize::from(slot), count),
                        at,
                        made_s,
                        slots,
                    )
                    .map(|(slots, _)| Decided {
                        sequenced: Sequenced {
                            region: pbd_core::net::ledger::NO_REGION,
                            seq: 0,
                            edit: Edit {
                                cell: 0,
                                layer: 0,
                                material: Material::Air,
                            },
                        },
                        slots,
                        floats: None,
                        falls: Vec::new(),
                    });
            }
            Request::Pick { drop } => {
                let slots = self.players[&player].slots.clone();
                return self
                    .pick(store, player, id, drop, slots)
                    .map(|(slots, _)| Decided {
                        sequenced: Sequenced {
                            region: pbd_core::net::ledger::NO_REGION,
                            seq: 0,
                            edit: Edit {
                                cell: 0,
                                layer: 0,
                                material: Material::Air,
                            },
                        },
                        slots,
                        floats: None,
                        falls: Vec::new(),
                    });
            }
        };
        let mut slots = self.players[&player].slots.clone();
        if let Some(slot) = slot {
            slots.select(usize::from(slot));
        }
        self.edit(
            store,
            player,
            id,
            Edit {
                cell,
                layer,
                material,
            },
            hands,
            slots,
        )
    }

    /// Decide one edit by `player` with the hands as asked, from `slots`:
    /// the path every edit takes, a remote request's and single player's
    /// alike. In process (design 18) the player's slots are the app's as
    /// they stand, because the game's other writers still change them
    /// outside the server until they move (task 2.2), and the hands are the
    /// ones the app settled (a dig's finds, a till's seed), which only a
    /// remote client is held to the server's own roll for (task 8.7).
    pub fn edit(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        edit: Edit,
        hands: Hands,
        slots: Slots,
    ) -> Result<Decided, Refusal> {
        let Edit {
            cell,
            layer,
            material,
        } = edit;
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        // Town land (`town-growth` design 13): refused for every player but
        // in their own plot, before anything else is asked.
        if !town_land(store, cell, player, self.world.terrain.radius_m).allows() {
            return Err(self.refuse(store, player, id, cell, Refusal::TownLand));
        }
        let Some(column) = self.column(store.edits(), cell) else {
            return Err(self.refuse(store, player, id, cell, Refusal::OutOfWorld));
        };
        let layer_at = usize::from(layer);
        let ask = Ask {
            cell,
            layer: layer_at,
            material,
            was: if accept::in_world(layer_at) {
                column.material(layer_at)
            } else {
                Material::Air
            },
            lamp_in_column: (0..column::LAYERS).any(|l| column.material(l).is_lamp()),
            hands,
        };
        let terrain = &self.world.terrain;
        let taken = match accept::edit(ask, &slots, || {
            accept::yield_of(terrain, store.edits(), ask.was, cell, layer_at)
        }) {
            Ok(taken) => taken,
            Err(refused) => {
                let reason = match refused {
                    Refused::OutOfWorld => Refusal::OutOfWorld,
                    Refused::Unchanged => Refusal::Unchanged,
                    Refused::LampTaken => Refusal::LampTaken,
                    Refused::EmptySlot => Refusal::EmptySlot,
                };
                return Err(self.refuse(store, player, id, cell, reason));
            }
        };
        // What floats out is a drop, written on the dig's line (design 23).
        let made = taken.floats.and_then(|item| {
            store.floating(&Author::Player(player), item, cell, layer, self.clock_s)
        });
        // Made durable and numbered before anything is answered: a store
        // that refuses leaves the world as it was.
        let Some(sequenced) = store.commit(&Author::Player(player), edit, &taken.slots) else {
            return Err(self.refuse(store, player, id, cell, Refusal::NotSaved));
        };
        if let Some(player) = self.players.get_mut(&player) {
            player.slots = taken.slots.clone();
        }
        // The deed, as the missions count it: a block dug or placed.
        let happened = if material == Material::Air {
            Happened::new(Kind::Gather, item_code(Item::Block(ask.was)), 1)
        } else {
            Happened::new(Kind::Place, item_code(Item::Block(material)), 1)
        };
        self.count_crew(store, player, &happened);
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: sequenced.region,
                seq: sequenced.seq,
            },
        );
        self.broadcast(ToClient::Change {
            region: sequenced.region,
            seq: sequenced.seq,
            change: Change::Edit {
                cell,
                layer,
                material,
            },
        });
        if let Some(drop) = made {
            self.broadcast(ToClient::Drop { drop });
        }
        let falls = self.settle_sand(store, cell, layer);
        Ok(Decided {
            sequenced,
            slots: taken.slots,
            floats: taken.floats,
            falls,
        })
    }

    /// The sand an edit at `cell`'s `layer` let fall (`falling-sand`): the
    /// core rule over the column as it now stands, each write committed under
    /// the sand's author and sent to everyone. A store that refuses one stops
    /// the fall there.
    pub fn settle_sand(&mut self, store: &mut impl Store, cell: u32, layer: u16) -> Vec<Edit> {
        let Some(column) = self.column(store.edits(), cell) else {
            return Vec::new();
        };
        let writes = pbd_core::falling_sand::settle(
            |l| column.material(l),
            column::LAYERS,
            usize::from(layer),
        );
        let author = sand_author(cell);
        let mut out = Vec::with_capacity(writes.len());
        for (layer, material) in writes {
            let edit = Edit {
                cell,
                layer,
                material,
            };
            let Some(sequenced) = store.commit_world(&author, edit) else {
                break;
            };
            self.broadcast(ToClient::Change {
                region: sequenced.region,
                seq: sequenced.seq,
                change: Change::Edit {
                    cell,
                    layer,
                    material,
                },
            });
            out.push(edit);
        }
        out
    }

    /// Decide a move in `player`'s pack, from `slots` (design 19): the core
    /// rule, then the store journals the slots after it. In process the
    /// slots are the app's as they stand (design 18).
    pub fn pack(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        mv: pbd_core::accept::PackMove,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Ok(moved) = accept::pack(&slots, mv) else {
            return Err(self.refuse_hands(player, id, Refusal::EmptySlot));
        };
        if !store.commit_pack(&Author::Player(player), &moved) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = moved.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        Ok(moved)
    }

    /// Decide a pickup of drop `drop_id` by `player`, from `slots` (design
    /// 19): the drop must be in the store; it gives by the core's give order
    /// and the store journals what is left on it. Returns the slots after
    /// and what is left. A drop that is gone is refused, so two players
    /// reaching one drop are given it once.
    pub fn pick(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        drop_id: u64,
        slots: Slots,
    ) -> Result<(Slots, u16), Refusal> {
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(drop) = store.drop(drop_id).filter(|d| d.count > 0) else {
            return Err(self.refuse_hands(player, id, Refusal::Gone));
        };
        let (taken, left) = accept::pick(&drop, &slots);
        if !store.commit_pick(&Author::Player(player), drop_id, left, &taken) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = taken.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        // Everyone's copy of the drop follows (design 23).
        self.broadcast(ToClient::DropLeft { id: drop_id, left });
        Ok((taken, left))
    }

    /// Decide a toss by `player` from `slots` (design 25): `count` of what
    /// slot `what.0` holds, to land at `at` (the body's frame), made at
    /// `made_s`. The store writes the toss line; everyone is told of the drop.
    #[allow(clippy::too_many_arguments)]
    pub fn toss(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        what: (usize, u16),
        at: glam::DVec3,
        made_s: f64,
        slots: Slots,
    ) -> Result<(Slots, ItemDrop), Refusal> {
        if !self.players.contains_key(&player) || !at.is_finite() {
            return Err(Refusal::Cheat);
        }
        let Ok((after, stack)) = accept::toss(&slots, what.0, what.1) else {
            return Err(self.refuse_hands(player, id, Refusal::EmptySlot));
        };
        let Some(drop) = store.commit_toss(&Author::Player(player), stack, at, made_s, &after)
        else {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        };
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Drop { drop });
        Ok((after, drop))
    }

    /// Decide a sowing by `player` from `slots` (design 26): the seed in
    /// slot `at.2` on the tilled soil at cell `at.0`'s layer `at.1`, sown at
    /// `now_s`. The plot record is written with the slots and sent to all.
    pub fn plant(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        at: (u32, u16, usize),
        now_s: f64,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        let (cell, layer, slot) = at;
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(column) = self.column(store.edits(), cell) else {
            return Err(self.refuse_hands(player, id, Refusal::OutOfWorld));
        };
        let l = usize::from(layer);
        let (ground, over) = (column.material(l), column.material(l + 1));
        let growing = plot_of(store, cell).is_some_and(|p| {
            let pl = usize::from(p.layer);
            p.crop().is_some()
                && column.material(pl) == Material::Tilled
                && column.material(pl + 1) == Material::Air
        });
        let place = self
            .place_of(cell, layer)
            .unwrap_or(pbd_core::farming::Place::NOWHERE);
        let (plot, after, _) = match pbd_core::farming::accept::plant(
            ground, over, growing, place, &slots, slot, layer, now_s,
        ) {
            Ok(done) => done,
            Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
        };
        self.commit_plot(store, player, id, cell, &plot, after)
    }

    /// Decide a harvest of `cell` by `player` from `slots` (design 26).
    pub fn harvest(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        cell: u32,
        now_s: f64,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(plot) = plot_of(store, cell) else {
            return Err(self.refuse_hands(player, id, Refusal::NoCrop));
        };
        let soil = self.soil(store, cell, plot.layer);
        let (bare, after, ..) =
            match pbd_core::farming::accept::harvest(&plot, &self.farm, soil, &slots, now_s) {
                Ok(done) => done,
                Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
            };
        self.commit_plot(store, player, id, cell, &bare, after)
    }

    /// Decide a watering of `cell` by `player` from the bucket held in
    /// `slots` (`crop-water` design 4 and 6): the plot with the bucket's
    /// share of moisture, and the player's bucket record a tenth more used,
    /// the slot an empty bucket at the last. One rule for single player and
    /// every joined player.
    pub fn water(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        cell: u32,
        now_s: f64,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::farming::water::{BucketSips, Vessel};
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(plot) = plot_of(store, cell) else {
            return Err(self.refuse_hands(player, id, Refusal::NoCrop));
        };
        let soil = self.soil(store, cell, plot.layer);
        let wet = match pbd_core::farming::accept::water(&plot, &self.farm, soil, &slots, now_s) {
            Ok(wet) => wet,
            Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
        };
        // The vessel in hand, a bucket or a watering can (design 12): its
        // own record counts its waterings.
        let Some((vessel, _)) = Vessel::in_item(slots.held().map(|s| s.item)) else {
            return Err(self.refuse_hands(player, id, Refusal::NoCrop));
        };
        let (kind, schema) = vessel.record();
        let used: BucketSips = store
            .record(kind, u64::from(player))
            .and_then(|r| r.read())
            .unwrap_or_default();
        let (used, empty) =
            used.watered_once(vessel.sips(self.bucket_sips), vessel.waterings(&self.farm));
        let mut after = slots;
        if empty {
            let at = after.selected();
            after.set(
                at,
                Some(pbd_core::inventory::Stack::new(
                    pbd_core::inventory::Item::Good(vessel.empty()),
                    1,
                )),
            );
        }
        let bucket = Record::of(kind, u64::from(player), schema, &used);
        if !store.commit_record(&Author::Player(player), bucket) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.commit_plot(store, player, id, cell, &wet, after)
    }

    /// Decide a bucket filled at a well by `player` from `slots`
    /// (`building-planner` design 18): the finished well in `cell` on
    /// ground `layer` (its windlass's `piece` record stands) fills the empty
    /// bucket in hand with fresh water and is not used up. The bucket's sips
    /// start over with it, written with the slots.
    pub fn draw_water(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (cell, layer): (u32, u16),
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::building::well;
        use pbd_core::building::{PIECE_RECORD, PieceBody};
        use pbd_core::farming::water::{BUCKET_KIND, BUCKET_SCHEMA, BucketSips, Vessel};
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let windlass = well::windlass(cell, layer);
        let standing = store
            .record(PIECE_RECORD, windlass.id())
            .and_then(|r| r.read::<PieceBody>())
            .and_then(|b| b.piece)
            .is_some_and(|p| p == windlass);
        let after = match well::draw(standing, &slots) {
            Ok(after) => after,
            Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
        };
        // The filled vessel's waterings start over (design 12: a can's
        // record, a bucket's).
        let (kind, schema) = Vessel::in_item(after.held().map(|s| s.item))
            .map_or((BUCKET_KIND, BUCKET_SCHEMA), |(v, _)| v.record());
        let bucket = Record::of(kind, u64::from(player), schema, &BucketSips::default());
        if !store.commit_record_with_hands(&Author::Player(player), bucket, &after) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        // Counted where the draw is answered (`hammers` design 13).
        self.count_crew(store, player, &Happened::new(Kind::Draw, "water", 1));
        Ok(after)
    }

    /// Decide `player` opening or shutting the sluice of the water mill in
    /// `cell` at `layer` (`early-power` design 13.4): the core's rule
    /// (`power::set_sluice`), the mill's `power-mill` record journaled
    /// naming them and sent to all. The shares follow on the next power
    /// tick ([`Server::publish_power`]).
    pub fn sluice(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (cell, layer): (u32, u16),
        open: bool,
    ) -> Result<(), Refusal> {
        self.mill_setting(store, player, id, (cell, layer), MillSetting::Sluice(open))
    }

    /// Decide `player` changing one setting of the mill in `cell` at
    /// `layer`: its sluice (design 13.4), a windmill's facing (15.1) or a
    /// water mill's clutch (15.4). The core's rule each, the mill's
    /// `power-mill` record journaled naming them with its other settings
    /// kept, and sent to all.
    fn mill_setting(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (cell, layer): (u32, u16),
        setting: MillSetting,
    ) -> Result<(), Refusal> {
        use pbd_core::power;
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let material = self
            .column(store.edits(), cell)
            .filter(|_| usize::from(layer) < column::LAYERS)
            .map_or(Material::Air, |c| c.material(usize::from(layer)));
        let was = store
            .record(power::MILL_KIND, pbd_core::station::record_id(cell, layer))
            .and_then(|r| r.read::<power::MillRecord>())
            .unwrap_or_default();
        let decided = match setting {
            MillSetting::Sluice(open) => power::set_sluice(material, cell, layer, open, was),
            MillSetting::Facing(facing) => power::set_facing(
                &power::PowerSettings::shipped().windmill,
                material,
                cell,
                layer,
                facing,
                self.clock_s,
                was,
            ),
            MillSetting::Clutch(shaft) => {
                let clutch = if shaft {
                    power::Clutch::Shaft
                } else {
                    power::Clutch::Line
                };
                power::set_clutch(material, cell, layer, clutch, was)
            }
        };
        let record = match decided {
            Ok(record) => record,
            Err(_) => return Err(self.refuse_hands(player, id, Refusal::NoMill)),
        };
        if !store.commit_record(&Author::Player(player), record.clone()) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(())
    }

    /// Decide `player` setting the standing order of the station in `cell`
    /// at `layer` (`early-automation` design 6, 9): the core's rule
    /// (`automation::set_order`), the `standing-order` record journaled
    /// naming them and sent to all. `recipe` is the recipe code's hash
    /// (`protocol::recipe_hash`), 0 for none.
    pub fn order(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (cell, layer): (u32, u16),
        recipe: u64,
    ) -> Result<(), Refusal> {
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let material = self
            .column(store.edits(), cell)
            .filter(|_| usize::from(layer) < column::LAYERS)
            .map_or(Material::Air, |c| c.material(usize::from(layer)));
        static BOOK: std::sync::OnceLock<pbd_core::station::RecipeBook> =
            std::sync::OnceLock::new();
        let book = BOOK.get_or_init(|| {
            pbd_core::station::RecipeFile::default()
                .resolve()
                .unwrap_or_default()
        });
        let chosen = if recipe == 0 {
            None
        } else {
            match book
                .recipes
                .iter()
                .find(|r| pbd_core::net::protocol::recipe_hash(&r.code) == recipe)
            {
                Some(r) => Some(r),
                None => return Err(self.refuse_hands(player, id, Refusal::NoOrder)),
            }
        };
        let record = match pbd_core::automation::set_order(material, cell, layer, chosen) {
            Ok(record) => record,
            Err(_) => return Err(self.refuse_hands(player, id, Refusal::NoOrder)),
        };
        self.commit_player_record(store, player, id, record)
    }

    /// Decide `player` setting the lever or the aqueduct gate in `cell` at
    /// `layer` (`early-automation` A7, 16.3): the core's rule
    /// (`automation::set_switch`), its `switch` record journaled naming
    /// them and sent to all. The networks follow on the next power tick.
    pub fn lever(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (cell, layer): (u32, u16),
        on: bool,
    ) -> Result<(), Refusal> {
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let material = self
            .column(store.edits(), cell)
            .filter(|_| usize::from(layer) < column::LAYERS)
            .map_or(Material::Air, |c| c.material(usize::from(layer)));
        let record = match pbd_core::automation::set_switch(material, cell, layer, on) {
            Ok(record) => record,
            Err(_) => return Err(self.refuse_hands(player, id, Refusal::NoSwitch)),
        };
        self.commit_player_record(store, player, id, record)
    }

    /// Decide `player`'s request of `town`'s growth tree (`town-growth`
    /// design 14): the core's rule (`Growth::serve`) on the town's
    /// `town_growth` record, the pack paying what the stash lacks, the
    /// record and the pack journaled in one line naming them, and the
    /// record sent to all. `act`'s top bit says the town is on water.
    pub fn growth(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        (town, node, act, arg): (u32, u16, u8, u32),
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::town_growth::tree::{Growth, GrowthAct, TREE_KIND, TREE_SCHEMA, TreeConfig};
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        static TREE: std::sync::OnceLock<TreeConfig> = std::sync::OnceLock::new();
        let cfg = TREE.get_or_init(TreeConfig::shipped);
        let water = act & 0x80 != 0;
        let (Some(act), Some(node)) = (
            GrowthAct::of_code(act & 0x7f),
            cfg.nodes.get(usize::from(node)),
        ) else {
            return Err(self.refuse_hands(player, id, Refusal::Growth));
        };
        let mut g: Growth = store
            .record(TREE_KIND, u64::from(town))
            .and_then(|r| r.read())
            .unwrap_or_default();
        let households = store
            .record(pbd_core::town_growth::LIFE_KIND, u64::from(town))
            .and_then(|r| r.read::<pbd_core::town_growth::TownLife>())
            .map_or(0, |l| l.people());
        let day = pbd_core::daylight::Clock {
            seconds: self.clock_s,
        }
        .day();
        let before: BTreeMap<String, u32> = cfg
            .prices
            .keys()
            .filter_map(|g| Some((g.clone(), slots.count(pbd_core::station::item_named(g)?))))
            .collect();
        let mut pack = before.clone();
        if g.serve(cfg, act, &node.id, arg, &mut pack, (households, water, day))
            .is_err()
        {
            return Err(self.refuse_hands(player, id, Refusal::Growth));
        }
        let mut after = slots.clone();
        for (good, n) in &before {
            let left = pack.get(good).copied().unwrap_or(0);
            if left < *n {
                let item = pbd_core::station::item_named(good).expect("counted");
                after.take_item(item, (n - left) as u16);
            }
        }
        let record = Record::of(TREE_KIND, u64::from(town), TREE_SCHEMA, &g);
        if !store.commit_record_with_hands(&Author::Player(player), record.clone(), &after) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(after)
    }

    /// Journal a record a player's request set, naming them, accept the
    /// request and send the record to all.
    fn commit_player_record(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        record: pbd_core::records::Record,
    ) -> Result<(), Refusal> {
        if !store.commit_record(&Author::Player(player), record.clone()) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(())
    }

    /// Publish the power networks' shares the host's tick decided
    /// (`early-power` design 13.3, 13.9): the server is the only one that
    /// publishes a share. Each share that changed, or a network that is
    /// new, goes to every player; nothing else is sent. Returns what was
    /// sent.
    pub fn publish_power(&mut self, shares: &pbd_core::power::Shares) -> Vec<(u64, u8)> {
        let changed = pbd_core::power::changed(&self.power, shares);
        self.power = shares.clone();
        for &(network, share) in &changed {
            self.broadcast(ToClient::Power { network, share });
        }
        changed
    }

    /// The shares as last published.
    pub fn power(&self) -> &pbd_core::power::Shares {
        &self.power
    }

    /// Every share as published, sent to one player: a joining player's
    /// first view of the lamps.
    pub fn send_power(&mut self, player: u32) {
        let all: Vec<(u64, u8)> = self.power.iter().map(|(k, v)| (*k, *v)).collect();
        for (network, share) in all {
            self.send(To::Player(player), ToClient::Power { network, share });
        }
    }

    /// Publish the host's railway (`land-transport` design 33): each track
    /// and train record that is new or changed since the last call goes to
    /// every player as the host holds it. The host lays, sets down, couples
    /// and drives; a joined player is shown it. Returns how many were sent.
    pub fn publish_rail(&mut self, store: &impl Store) -> usize {
        use pbd_core::rail::{track::TRACK_KIND, train::TRAIN_KIND};
        let mut sent = 0;
        for kind in [TRACK_KIND, TRAIN_KIND] {
            for record in store.records_of(kind) {
                let key = (record.kind.clone(), record.id);
                if self.rail.get(&key) != Some(&record) {
                    self.rail.insert(key, record.clone());
                    self.broadcast(ToClient::Record { record });
                    sent += 1;
                }
            }
        }
        sent
    }

    /// The railway as published, sent to one player: a joining player's
    /// first view of it. Tracks go before trains.
    pub fn send_rail(&mut self, player: u32) {
        use pbd_core::rail::track::TRACK_KIND;
        let mut all: Vec<Record> = self.rail.values().cloned().collect();
        all.sort_by_key(|r| r.kind != TRACK_KIND);
        for record in all {
            self.send(To::Player(player), ToClient::Record { record });
        }
    }

    /// Where a train is and how fast (`land-transport` design 33), to every
    /// player: the host sends it while the train moves and once when it
    /// stops. Nothing is stored; the train's record is written at rest.
    pub fn publish_train(&mut self, train: u64, track: u64, u: f64, speed: f32) {
        if u.is_finite() && speed.is_finite() {
            self.broadcast(ToClient::Train {
                train,
                track,
                u,
                speed,
            });
        }
    }

    /// Decide a sapling planted by `player` from `slots` (`tree-saplings`
    /// design 3): the sapling in slot `at.2` on layer `at.1` of cell
    /// `at.0`, where the cell's tree has given all `axe_logs` and no sapling
    /// grows. The `sapling` record is written with the slots and sent to all.
    #[allow(clippy::too_many_arguments)]
    pub fn plant_sapling(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        at: (u32, u16, usize),
        axe_logs: u16,
        now_s: f64,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::saplings::{SAPLING_KIND, SAPLING_SCHEMA, Sapling};
        let (cell, layer, slot) = at;
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(column) = self.column(store.edits(), cell) else {
            return Err(self.refuse_hands(player, id, Refusal::OutOfWorld));
        };
        let l = usize::from(layer);
        let (ground, over) = (column.material(l), column.material(l + 1));
        let felled = store
            .record(pbd_core::gather::TREE_KIND, u64::from(cell))
            .and_then(|r| r.read::<pbd_core::gather::TreeTaken>())
            .is_some_and(|t| t.logs >= axe_logs);
        let growing = store
            .record(SAPLING_KIND, u64::from(cell))
            .and_then(|r| r.read::<Sapling>())
            .is_some_and(|s| s.growing());
        let (sapling, after) = match pbd_core::saplings::accept::plant(
            ground, over, felled, growing, &slots, slot, layer, now_s,
        ) {
            Ok(done) => done,
            Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
        };
        let record = Record::of(SAPLING_KIND, u64::from(cell), SAPLING_SCHEMA, &sapling);
        if !store.commit_record_with_hands(&Author::Player(player), record.clone(), &after) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(after)
    }

    /// Decide a propagule planted by `player` from `slots`
    /// (`regrow-everything` design 7): what slot `at.2` holds on layer
    /// `at.1` of cell `at.0`, on its ground, in its climate, where no crop,
    /// sapling or planted plant grows and `tree_stands` (the generated tree,
    /// as the caller sees it) is false. The `plant` record is written with
    /// the slots and sent to all.
    #[allow(clippy::too_many_arguments)]
    pub fn plant_propagule(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        at: (u32, u16, usize),
        tree_stands: bool,
        axe_logs: u16,
        now_s: f64,
        slots: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::regrow::{PLANT_KIND, PLANT_SCHEMA, Planted};
        let (cell, layer, slot) = at;
        if !self.players.contains_key(&player) {
            return Err(Refusal::Cheat);
        }
        let Some(column) = self.column(store.edits(), cell) else {
            return Err(self.refuse_hands(player, id, Refusal::OutOfWorld));
        };
        let l = usize::from(layer);
        let (ground, over) = (column.material(l), column.material(l + 1));
        let climate = pbd_core::cell_key::key_direction(cell).and_then(|d| {
            let height = column::layer_altitude(l) + 1.0;
            pbd_core::farming::Climate::of(pbd_core::planet_gen::biome_at(
                &self.world.terrain,
                d,
                height,
            ))
        });
        let crop = plot_of(store, cell).is_some_and(|p| p.crop().is_some());
        let sapling = store
            .record(pbd_core::saplings::SAPLING_KIND, u64::from(cell))
            .and_then(|r| r.read::<pbd_core::saplings::Sapling>())
            .is_some_and(|s| s.growing());
        let planted = store
            .record(PLANT_KIND, u64::from(cell))
            .and_then(|r| r.read::<Planted>())
            .is_some_and(|p| p.stands(axe_logs));
        let occupied = tree_stands || crop || sapling || planted;
        let (plant, after) = match pbd_core::regrow::accept::plant(
            ground, over, climate, occupied, &slots, slot, layer, now_s,
        ) {
            Ok(done) => done,
            Err(refused) => return Err(self.refuse_hands(player, id, refused.into())),
        };
        let record = Record::of(PLANT_KIND, u64::from(cell), PLANT_SCHEMA, &plant);
        if !store.commit_record_with_hands(&Author::Player(player), record.clone(), &after) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(after)
    }

    /// Write a plot with the slots after, answer, and send the record to all.
    fn commit_plot(
        &mut self,
        store: &mut impl Store,
        player: u32,
        id: u32,
        cell: u32,
        plot: &pbd_core::farming::Plot,
        after: Slots,
    ) -> Result<Slots, Refusal> {
        use pbd_core::farming::{PLOT_KIND, PLOT_SCHEMA};
        let record = Record::of(PLOT_KIND, u64::from(cell), PLOT_SCHEMA, plot);
        if !store.commit_record_with_hands(&Author::Player(player), record.clone(), &after) {
            return Err(self.refuse_hands(player, id, Refusal::NotSaved));
        }
        self.players.get_mut(&player).expect("checked").slots = after.clone();
        self.send(
            To::Player(player),
            ToClient::Accepted {
                id,
                region: 0,
                seq: 0,
            },
        );
        self.broadcast(ToClient::Record { record });
        Ok(after)
    }

    /// Refuse a request about the hands. The slots go back with the
    /// inventory's message (task 8.2); until then the client keeps its own.
    fn refuse_hands(&mut self, player: u32, id: u32, reason: Refusal) -> Refusal {
        self.send(To::Player(player), ToClient::Refused { id, reason });
        reason
    }

    /// Refuse a request, and re-send what the requester may have predicted
    /// wrongly (design 15.3): the cell's region whole. The slots go when the
    /// inventory has its message (task 8.2).
    fn refuse(
        &mut self,
        store: &impl Store,
        player: u32,
        id: u32,
        cell: u32,
        reason: Refusal,
    ) -> Refusal {
        self.send(To::Player(player), ToClient::Refused { id, reason });
        if let Some(region) = pbd_core::cell_key::region::of_key(cell) {
            let snap = store.ledger().snapshot(region, store.edits());
            self.send(
                To::Player(player),
                ToClient::Snapshot {
                    region,
                    seq: snap.seq,
                    bytes: snap.bytes,
                },
            );
        }
        reason
    }

    /// Send a remote player their own slots (design 22). The host's own
    /// player, 0, holds the app's slots already (design 18).
    fn send_slots(&mut self, player: u32) {
        if player == 0 {
            return;
        }
        if let Some(slots) = self.players.get(&player).map(|p| p.slots.clone()) {
            self.send(To::Player(player), ToClient::Slots { slots });
        }
    }

    fn reject(&mut self, connection: u64, reason: JoinRefusal) {
        self.send(To::Connection(connection), ToClient::Rejected { reason });
    }

    fn send(&mut self, to: To, message: ToClient) {
        self.outbox.push((to, message));
    }

    fn broadcast(&mut self, message: ToClient) {
        let players: Vec<u32> = self.players.keys().copied().collect();
        for player in players {
            self.send(To::Player(player), message.clone());
        }
    }
}

/// The world's `crop_water` time, if it has taken up the rule.
/// What `cell` is to `player` over the store's town plans (`town-growth`
/// design 13): the one rule, as the server reads it.
pub fn town_land(
    store: &impl Store,
    cell: u32,
    player: u32,
    radius_m: f32,
) -> pbd_core::town_growth::land::Land {
    use pbd_core::town_growth::{PLAN_KIND, TownPlan};
    let plans: Vec<(u64, TownPlan)> = store
        .records_of(PLAN_KIND)
        .iter()
        .filter_map(|r| Some((r.id, r.read::<TownPlan>()?)))
        .collect();
    pbd_core::town_growth::land::land_at(
        plans.iter().map(|(site, plan)| (*site, plan)),
        cell,
        player,
        radius_m,
    )
}

fn crop_water_since(store: &impl Store) -> Option<f64> {
    use pbd_core::farming::water::{CROP_WATER_ID, CROP_WATER_KIND, Since};
    store
        .record(CROP_WATER_KIND, CROP_WATER_ID)?
        .read::<Since>()
        .map(|s| s.since_s)
}

/// A cell's plot record, read (design 26).
fn plot_of(store: &impl Store, cell: u32) -> Option<pbd_core::farming::Plot> {
    store
        .record(pbd_core::farming::PLOT_KIND, u64::from(cell))?
        .read()
}

/// A decision that changed the hands only, as a [`Decided`].
fn no_edit(slots: Slots) -> Decided {
    Decided {
        sequenced: Sequenced {
            region: pbd_core::net::ledger::NO_REGION,
            seq: 0,
            edit: Edit {
                cell: 0,
                layer: 0,
                material: Material::Air,
            },
        },
        slots,
        floats: None,
        falls: Vec::new(),
    }
}

/// The author a fall of sand in `cell` is journaled under (`falling-sand`):
/// `@wsand:cell/<cell>`.
pub fn sand_author(cell: u32) -> Author {
    Author::World {
        process: "sand".into(),
        kind: "cell".into(),
        id: u64::from(cell),
    }
}

pub mod survival;

#[cfg(test)]
mod tests;
