use super::*;
use pbd_core::cell_key::{Address, key};
use pbd_core::net::protocol::{PROTOCOL, PROTOCOL_MIN};
use pbd_core::terrain::{GENERATOR_VERSION, TOPOLOGY_VERSION};

fn versions() -> Versions {
    Versions {
        protocol: PROTOCOL,
        protocol_min: PROTOCOL_MIN,
        topology: TOPOLOGY_VERSION,
        generator: GENERATOR_VERSION,
        content: 7,
        world: 99,
    }
}

fn server() -> (Server, MemoryStore) {
    let world = World {
        terrain: TerrainConfig::for_version(GENERATOR_VERSION).expect("the current generator"),
        worms: WormField::DEFAULT,
        versions: versions(),
    };
    (Server::new(world, 1000.0), MemoryStore::new(Edits::new()))
}

fn hello(key: u8) -> ToServer {
    ToServer::Hello {
        versions: versions(),
        key: [key; 16],
        name: format!("player {key}"),
    }
}

/// Dry ground cells: a surface with air over it, no water in the column.
fn dry_cells(s: &Server, count: usize) -> Vec<(u32, u16)> {
    let mut out = Vec::new();
    'faces: for face in 0..20u8 {
        for n in 0..40u32 {
            let a = Address {
                face,
                level: 11,
                i: 200 + n * 23,
                j: 300 + n * 17,
            };
            let Some(cell) = key(a) else { continue };
            let column = s.column(&Edits::new(), cell).unwrap();
            let Some(top) = column.surface() else {
                continue;
            };
            if column.material(top + 1) == Material::Air
                && (0..column::LAYERS).all(|l| !column.material(l).is_water())
                && !column.material(top).is_lamp()
            {
                out.push((cell, top as u16));
                if out.len() == count {
                    break 'faces;
                }
            }
        }
    }
    assert_eq!(out.len(), count, "dry ground found");
    out
}

fn joined(s: &mut Server, keys: &[u8], slots: Slots) -> Vec<u32> {
    let players = keys
        .iter()
        .enumerate()
        .map(|(n, &k)| s.join(n as u64, &hello(k), slots.clone()).unwrap())
        .collect();
    s.drain();
    players
}

/// Task 4.1: requests are decided, journaled with ascending sequences per
/// region, answered, and sent to every player in the server's order.
#[test]
fn requests_are_journaled_in_order_and_sent_to_everyone() {
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    assert_eq!(players, vec![0, 1]);
    let cells = dry_cells(&s, 3);
    let mut id = 0;
    for &(cell, top) in &cells {
        for layer in [top, top - 1] {
            id += 1;
            s.handle(
                &mut st,
                0,
                ToServer::Request {
                    id,
                    request: Request::Dig { cell, layer },
                },
            );
        }
    }
    let journal = &st.entries;
    assert_eq!(journal.len(), 6);
    // Ascending within each region, from 1.
    let mut last: BTreeMap<u32, u64> = BTreeMap::new();
    for (author, sequenced, _) in journal {
        assert_eq!(*author, Author::Player(0));
        let prev = last.insert(sequenced.region, sequenced.seq).unwrap_or(0);
        assert_eq!(sequenced.seq, prev + 1);
    }
    for (cell, top) in &cells {
        assert_eq!(
            s.column(&st.edits, *cell)
                .unwrap()
                .material(usize::from(*top)),
            Material::Air
        );
    }
    // Each request: Accepted to its player, then the change to both, then
    // the dug block's drop to both (design 23).
    let out = s.drain();
    assert_eq!(out.len(), 6 * 5);
    for chunk in out.chunks(5) {
        assert!(matches!(
            chunk[0],
            (To::Player(0), ToClient::Accepted { .. })
        ));
        assert!(matches!(chunk[1], (To::Player(0), ToClient::Change { .. })));
        assert!(matches!(chunk[2], (To::Player(1), ToClient::Change { .. })));
        assert!(matches!(chunk[3], (To::Player(0), ToClient::Drop { .. })));
        assert!(matches!(chunk[4], (To::Player(1), ToClient::Drop { .. })));
    }
    // The ledger is the world's: its digest is a recompute of the edits.
    for (_, sequenced, _) in &st.entries {
        let r = sequenced.region;
        assert_eq!(
            st.ledger.digest(r),
            pbd_core::net::digest::recompute(r, &st.edits)
        );
    }
}

/// Two players dig the same layer: the server's order decides, the second
/// is refused as unchanged and re-sent the region, and only one dig is in
/// the journal.
#[test]
fn two_players_on_one_cell_are_ordered_by_the_server() {
    let (mut s, mut st) = server();
    joined(&mut s, &[1, 2], Slots::default());
    let (cell, top) = dry_cells(&s, 1)[0];
    s.handle(
        &mut st,
        1,
        ToServer::Request {
            id: 7,
            request: Request::Dig { cell, layer: top },
        },
    );
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 3,
            request: Request::Dig { cell, layer: top },
        },
    );
    assert_eq!(st.entries.len(), 1);
    assert_eq!(st.entries[0].0, Author::Player(1));
    let out = s.drain();
    let refused: Vec<_> = out
        .iter()
        .filter(|(to, m)| {
            *to == To::Player(0)
                && matches!(m, ToClient::Refused { .. } | ToClient::Snapshot { .. })
        })
        .collect();
    assert!(matches!(
        refused[0].1,
        ToClient::Refused {
            id: 3,
            reason: Refusal::Unchanged
        }
    ));
    let ToClient::Snapshot { seq, bytes, .. } = &refused[1].1 else {
        panic!("the region follows the refusal")
    };
    assert_eq!(*seq, 1);
    let (_, held) = pbd_core::net::digest::snapshot_edits(bytes).unwrap();
    assert_eq!(
        held,
        vec![Edit {
            cell,
            layer: top,
            material: Material::Air
        }]
    );
}

/// A place spends the slot it names; an empty slot is refused; a journal
/// that refuses changes nothing.
#[test]
fn a_place_spends_and_a_refusal_changes_nothing() {
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Stone), 2);
    joined(&mut s, &[1], slots);
    let (cell, top) = dry_cells(&s, 1)[0];
    let above = top + 1;
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 1,
            request: Request::Place {
                cell,
                layer: above,
                slot: 0,
            },
        },
    );
    assert_eq!(
        s.column(&st.edits, cell)
            .unwrap()
            .material(usize::from(above)),
        Material::Stone
    );
    assert_eq!(s.player(0).unwrap().slots.get(0).unwrap().count, 1);
    // Slot 5 holds nothing.
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 2,
            request: Request::Place {
                cell,
                layer: above + 1,
                slot: 5,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| matches!(
        m,
        ToClient::Refused {
            id: 2,
            reason: Refusal::EmptySlot
        }
    )));
    // The writer fails: the dig is refused and the world stays.
    st.failed = true;
    let before = &st.edits.len();
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 3,
            request: Request::Dig { cell, layer: above },
        },
    );
    assert_eq!(&st.edits.len(), before);
    assert_eq!(
        s.column(&st.edits, cell)
            .unwrap()
            .material(usize::from(above)),
        Material::Stone
    );
    assert!(s.drain().iter().any(|(_, m)| matches!(
        m,
        ToClient::Refused {
            id: 3,
            reason: Refusal::NotSaved
        }
    )));
    assert_eq!(s.player(0).unwrap().slots.get(0).unwrap().count, 1);
}

/// Design 9: a build of another world or generator is refused; the same
/// install key gets the same number back; a ninth player is refused.
#[test]
fn a_join_is_checked_and_numbered() {
    let (mut s, _) = server();
    let wrong = ToServer::Hello {
        versions: Versions {
            generator: 1,
            ..versions()
        },
        key: [9; 16],
        name: "x".into(),
    };
    assert_eq!(s.join(50, &wrong, Slots::default()), None);
    assert_eq!(
        s.drain(),
        vec![(
            To::Connection(50),
            ToClient::Rejected {
                reason: JoinRefusal::WorldVersion
            }
        )]
    );
    for k in 0..MAX_PLAYERS as u8 {
        assert_eq!(
            s.join(u64::from(k), &hello(k), Slots::default()),
            Some(u32::from(k))
        );
    }
    assert_eq!(s.join(60, &hello(200), Slots::default()), None);
    s.leave(3);
    assert_eq!(
        s.join(61, &hello(3), Slots::default()),
        Some(3),
        "the same key, the same number"
    );
}

/// Design 11 and 15.8: a server with nobody on it does not advance its
/// clock; with a player on, it runs and is sent every five seconds.
#[test]
fn the_clock_runs_only_while_someone_plays() {
    let (mut s, _) = server();
    for _ in 0..200 {
        s.tick(TICK_S);
    }
    assert_eq!(s.clock_s(), 1000.0);
    joined(&mut s, &[1], Slots::default());
    for _ in 0..(20 * 11) {
        s.tick(TICK_S);
    }
    assert!((s.clock_s() - 1011.0).abs() < 1e-6);
    let clocks = s
        .drain()
        .into_iter()
        .filter(|(_, m)| matches!(m, ToClient::Clock { .. }))
        .count();
    assert_eq!(clocks, 2);
}

/// Design 19: a pack move is decided by the core rule and journaled; one
/// from an empty slot is refused and journals nothing.
#[test]
fn a_pack_move_goes_through_the_server() {
    use pbd_core::accept::PackMove;
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Stone), 10);
    joined(&mut s, &[1], slots.clone());
    let mv = PackMove::Shift {
        from: 0,
        to: 12,
        count: 4,
    };
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 1,
            request: Request::Pack(mv),
        },
    );
    let mut by_hand = slots.clone();
    by_hand.shift(0, 12, 4);
    assert_eq!(s.player(0).unwrap().slots, by_hand);
    assert_eq!(st.hands, vec![(Author::Player(0), None, by_hand.clone())]);
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 2,
            request: Request::Pack(PackMove::Send { index: 7 }),
        },
    );
    assert_eq!(st.hands.len(), 1, "an empty slot's move is refused");
    assert!(s.drain().iter().any(|(_, m)| matches!(
        m,
        ToClient::Refused {
            id: 2,
            reason: Refusal::EmptySlot
        }
    )));
}

/// Design 19: two players reach one drop; the first is given it and the
/// second is refused as gone, so it is given once. A partial pickup leaves
/// the rest on the drop.
#[test]
fn two_players_reaching_one_drop_are_given_it_once() {
    let (mut s, mut st) = server();
    joined(&mut s, &[1, 2], Slots::default());
    let item = Item::Block(Material::Dirt);
    st.drops.insert(
        9,
        ItemDrop {
            id: 9,
            item,
            count: 3,
            position: glam::DVec3::ZERO,
            made_s: 0.0,
        },
    );
    s.handle(
        &mut st,
        1,
        ToServer::Request {
            id: 1,
            request: Request::Pick { drop: 9 },
        },
    );
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 2,
            request: Request::Pick { drop: 9 },
        },
    );
    assert_eq!(s.player(1).unwrap().slots.get(0).map(|x| x.count), Some(3));
    assert_eq!(s.player(0).unwrap().slots.get(0), None);
    assert!(st.drops.is_empty());
    assert_eq!(st.hands.len(), 1);
    assert_eq!(st.hands[0].1, Some((9, 0)));
    assert!(s.drain().iter().any(|(to, m)| *to == To::Player(0)
        && matches!(
            m,
            ToClient::Refused {
                id: 2,
                reason: Refusal::Gone
            }
        )));
    // A pack with room for only part of a drop leaves the rest on it.
    let mut full = Slots::default();
    assert!(
        full.give(Item::Block(Material::Stone), u16::MAX) > 0,
        "every slot full"
    );
    assert_eq!(full.take(5, 2), 2);
    st.drops.insert(
        10,
        ItemDrop {
            id: 10,
            item: Item::Block(Material::Stone),
            count: 5,
            position: glam::DVec3::ZERO,
            made_s: 0.0,
        },
    );
    let (_, left) = s.pick(&mut st, 0, 3, 10, full).unwrap();
    assert_eq!(left, 3);
    assert_eq!(st.drops[&10].count, 3);
}

/// A crew chain of one objective, seven blocks of anything dug by two
/// hands (`coop-missions` design 3).
fn crew_chain() -> pbd_core::missions::crew::CrewChain {
    use pbd_core::missions::crew::{CrewFile, CrewMissionEntry, CrewObjectiveEntry};
    let file = CrewFile {
        grace_s: 300.0,
        missions: vec![CrewMissionEntry {
            id: "house-site".into(),
            needs: vec![],
            icon: String::new(),
            objectives: vec![CrewObjectiveEntry {
                kind: Kind::Gather,
                what: "any".into(),
                count: 7,
                hands: 2,
                each: 0,
            }],
        }],
    };
    let catalog = pbd_core::missions::Catalog {
        live: Kind::LIVE.into_iter().collect(),
        ..Default::default()
    };
    file.resolve(&catalog, &[]).expect("resolves")
}

/// `coop-missions` task 2.1: two players' digs, decided by the server,
/// count into the world's one crew record with each share right; the store
/// journals it, and a server opened on that record again keeps both.
#[test]
fn two_players_digs_count_into_the_crew_record() {
    use pbd_core::missions::crew::{CREW_MISSIONS_ID, CREW_MISSIONS_KIND, CrewProgress};
    let (mut s, mut st) = server();
    s.set_crew(crew_chain(), CrewProgress::default());
    joined(&mut s, &[1, 2], Slots::default());
    let cells = dry_cells(&s, 7);
    for (n, &(cell, layer)) in cells.iter().enumerate() {
        let id = n as u32 + 1;
        let player = if n < 3 { 0 } else { 1 };
        s.handle(
            &mut st,
            player,
            ToServer::Request {
                id,
                request: Request::Dig { cell, layer },
            },
        );
        if n == 5 {
            // Six dug: the record as journaled, read back as a reload does.
            let saved = st
                .records
                .get(CREW_MISSIONS_KIND, CREW_MISSIONS_ID)
                .unwrap();
            let back = CrewProgress::from_records(&st.records).unwrap();
            assert_eq!(back, s.crew().unwrap().progress);
            assert_eq!(saved.read::<CrewProgress>().unwrap(), back);
        }
    }
    assert_eq!(st.entries.len(), 7, "every dig accepted");
    let crew = s.crew().unwrap();
    let site = crew.chain.chain.get("house-site").unwrap();
    assert!(crew.progress.is_done("house-site"));
    let shares = crew.progress.shares(site, 0);
    assert_eq!(shares, BTreeMap::from([(0, 3), (1, 4)]));
    // A reload: a new server on the journaled record keeps both shares.
    let saved = CrewProgress::from_records(&st.records).unwrap();
    assert_eq!(saved.shares(site, 0), shares);
    assert!(saved.is_done("house-site"));
    let (mut again, _) = server();
    again.set_crew(crew_chain(), saved.clone());
    assert_eq!(again.crew().unwrap().progress, saved);
}

/// A store that takes every edit and refuses every record.
struct NoRecords(MemoryStore);

impl Store for NoRecords {
    fn edits(&self) -> &Edits {
        self.0.edits()
    }
    fn ledger(&self) -> &Ledger {
        self.0.ledger()
    }
    fn commit(&mut self, author: &Author, edit: Edit, carried: &Slots) -> Option<Sequenced> {
        self.0.commit(author, edit, carried)
    }
    fn floating(
        &mut self,
        author: &Author,
        item: Item,
        cell: u32,
        layer: u16,
        made_s: f64,
    ) -> Option<ItemDrop> {
        self.0.floating(author, item, cell, layer, made_s)
    }
    fn commit_pack(&mut self, author: &Author, carried: &Slots) -> bool {
        self.0.commit_pack(author, carried)
    }
    fn drop(&self, id: u64) -> Option<ItemDrop> {
        self.0.drop(id)
    }
    fn commit_pick(&mut self, author: &Author, id: u64, left: u16, carried: &Slots) -> bool {
        self.0.commit_pick(author, id, left, carried)
    }
    fn commit_record(&mut self, _: &Author, _: Record) -> bool {
        false
    }
    fn record(&self, kind: &str, id: u64) -> Option<Record> {
        self.0.record(kind, id)
    }
    fn records_of(&self, kind: &str) -> Vec<Record> {
        self.0.records_of(kind)
    }
    fn commit_record_with_hands(
        &mut self,
        author: &Author,
        record: Record,
        carried: &Slots,
    ) -> bool {
        self.0.commit_record_with_hands(author, record, carried)
    }
    fn commit_toss(
        &mut self,
        author: &Author,
        stack: pbd_core::inventory::Stack,
        at: glam::DVec3,
        made_s: f64,
        carried: &Slots,
    ) -> Option<ItemDrop> {
        self.0.commit_toss(author, stack, at, made_s, carried)
    }
}

/// A crew record the store refuses leaves the crew's progress as it was;
/// the dig it came from was durable first, and stands.
#[test]
fn a_refused_crew_record_changes_nothing() {
    use pbd_core::missions::crew::CrewProgress;
    let (mut s, st) = server();
    let mut st = NoRecords(st);
    s.set_crew(crew_chain(), CrewProgress::default());
    joined(&mut s, &[1], Slots::default());
    let (cell, layer) = dry_cells(&s, 1)[0];
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 1,
            request: Request::Dig { cell, layer },
        },
    );
    assert_eq!(st.0.entries.len(), 1, "the dig stands");
    assert_eq!(s.crew().unwrap().progress, CrewProgress::default());
}

/// A server with no crew chain, single player's today, counts nothing and
/// journals no record.
#[test]
fn a_world_with_no_crew_chain_journals_no_crew_record() {
    let (mut s, mut st) = server();
    joined(&mut s, &[1], Slots::default());
    let (cell, layer) = dry_cells(&s, 1)[0];
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 1,
            request: Request::Dig { cell, layer },
        },
    );
    assert_eq!(st.entries.len(), 1);
    assert!(st.records.is_empty());
}

// ------------------------------------------------ survival (task 4.1)

use crate::survival::{Act, VITALS_EVERY_S, VITALS_KIND, vitals_of};
use pbd_core::survival::health::Cause;
use pbd_core::survival::temperature::Exposure;
use pbd_core::survival::{Conditions, Event, SurvivalConfig, Vitals, WorldMode};

#[test]
fn a_long_dive_drains_health_and_surfacing_refills_breath() {
    let cfg = SurvivalConfig::shipped();
    let (mut s, mut store) = server();
    let p = joined(&mut s, &[1], Slots::new())[0];
    s.set_vitals(p, vitals_of(&cfg, WorldMode::Survival, &store.records, p));
    let dive = Conditions {
        head_in_water: true,
        in_deep_water: true,
        exposure: Exposure {
            air_c: 20.0,
            in_water: true,
            ..Exposure::default()
        },
        ..Conditions::default()
    };
    // Breath runs out after its 30 s, then health drains at 5 a second.
    for _ in 0..400 {
        s.survive(&mut store, &cfg, p, &dive, 0.1).unwrap();
    }
    let v = s.vitals(p).unwrap().clone();
    assert_eq!(v.breath.breath_s, 0.0);
    assert!((v.health - 50.0).abs() < 1.0, "{}", v.health);
    // Journaled as it went: the record holds the drained bar.
    let saved: Vitals = store
        .records
        .get(VITALS_KIND, u64::from(p))
        .and_then(|r| r.read())
        .unwrap();
    // (at most VITALS_EVERY_S behind: 5 s of drowning is 25 points)
    assert!(
        saved.health < v.health + 26.0 && saved.health < 80.0,
        "{}",
        saved.health
    );
    let surfaced = Conditions::default();
    for _ in 0..40 {
        s.survive(&mut store, &cfg, p, &surfaced, 0.1).unwrap();
    }
    let v = s.vitals(p).unwrap();
    assert!((v.breath.breath_s - cfg.breath.under_s).abs() < 1e-3);
}

#[test]
fn an_explorer_world_has_no_vitals_and_an_old_save_reads_explorer() {
    let cfg = SurvivalConfig::shipped();
    let (mut s, mut store) = server();
    let p = joined(&mut s, &[1], Slots::new())[0];
    // A save from before survival has no mode: Explorer, no bars.
    let mode = WorldMode::of_saved(None);
    s.set_vitals(p, vitals_of(&cfg, mode, &store.records, p));
    assert!(
        s.survive(&mut store, &cfg, p, &Conditions::default(), 1.0)
            .is_none()
    );
    assert!(
        s.survival_act(&mut store, &cfg, p, Act::Hit(Cause::Fall, 50.0))
            .is_none()
    );
    assert!(store.records.get(VITALS_KIND, u64::from(p)).is_none());
}

#[test]
fn vitals_are_journaled_on_a_hit_and_every_few_seconds_and_read_back() {
    let cfg = SurvivalConfig::shipped();
    let (mut s, mut store) = server();
    let p = joined(&mut s, &[1], Slots::new())[0];
    s.set_vitals(p, vitals_of(&cfg, WorldMode::Survival, &store.records, p));
    // Ticking alone writes nothing until VITALS_EVERY_S has passed.
    s.survive(&mut store, &cfg, p, &Conditions::default(), 1.0);
    assert!(store.records.get(VITALS_KIND, u64::from(p)).is_none());
    s.survive(&mut store, &cfg, p, &Conditions::default(), VITALS_EVERY_S);
    assert!(store.records.get(VITALS_KIND, u64::from(p)).is_some());
    // A hit is written at once.
    let acted = s
        .survival_act(&mut store, &cfg, p, Act::Hit(Cause::Fall, 100.0))
        .unwrap();
    assert!(acted.events.contains(&Event::Died(Cause::Fall)));
    // A reopened world (a new server over the same records) reads it back.
    let (mut again, _) = server();
    let q = joined(&mut again, &[1], Slots::new())[0];
    again.set_vitals(q, vitals_of(&cfg, WorldMode::Survival, &store.records, q));
    assert!(again.vitals(q).unwrap().is_dead());
    // Waking up is journaled too: full health, half food.
    s.survival_act(&mut store, &cfg, p, Act::WakeUp).unwrap();
    let saved: Vitals = store
        .records
        .get(VITALS_KIND, u64::from(p))
        .and_then(|r| r.read())
        .unwrap();
    assert_eq!(saved.health, cfg.health.max_pts);
    assert_eq!(saved.food_fp as f32, cfg.food.wake_fp);
}

/// The messages queued for `player`, in order.
fn to_player(s: &mut Server, player: u32) -> Vec<ToClient> {
    s.drain()
        .into_iter()
        .filter(|(to, _)| *to == To::Player(player))
        .map(|(_, m)| m)
        .collect()
}

/// Design 22: a remote player is sent their slots after the welcome, and a
/// place is answered, then followed by their slots with the block spent.
#[test]
fn a_remote_players_place_is_followed_by_their_slots() {
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    let mut carried = Slots::default();
    carried.set(0, Some(Stack::new(Item::Block(Material::Stone), 3)));
    let host = s.join(0, &hello(1), carried.clone()).unwrap();
    let guest = s.join(1, &hello(2), carried).unwrap();
    assert_eq!((host, guest), (0, 1));
    let sent = s.drain();
    // The host's own player is never sent slots; the guest is, after its
    // welcome.
    let slots_to = |p: u32| {
        sent.iter()
            .filter(|(to, m)| *to == To::Player(p) && matches!(m, ToClient::Slots { .. }))
            .count()
    };
    assert_eq!((slots_to(0), slots_to(1)), (0, 1));
    let (cell, top) = dry_cells(&s, 1)[0];
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 4,
            request: Request::Place {
                cell,
                layer: top + 1,
                slot: 0,
            },
        },
    );
    let got = to_player(&mut s, guest);
    let accepted = got
        .iter()
        .position(|m| matches!(m, ToClient::Accepted { id: 4, .. }))
        .unwrap_or_else(|| panic!("accepted: {got:?}"));
    let Some(ToClient::Slots { slots }) = got.last() else {
        panic!("the slots come last: {got:?}");
    };
    assert!(got.len() - 1 > accepted);
    assert_eq!(slots.get(0).map(|stack| stack.count), Some(2));
    assert_eq!(slots, &s.player(guest).unwrap().slots);
}

/// Design 22: a refused place is answered with the slots as they were, so
/// a prediction can be put back.
#[test]
fn a_refused_place_is_answered_with_the_slots_as_they_were() {
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    let (cell, top) = dry_cells(&s, 1)[0];
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 2,
            request: Request::Place {
                cell,
                layer: top + 1,
                slot: 0,
            },
        },
    );
    let got = to_player(&mut s, players[1]);
    assert!(
        matches!(got.first(), Some(ToClient::Refused { id: 2, .. })),
        "{got:?}"
    );
    assert_eq!(
        got.last(),
        Some(&ToClient::Slots {
            slots: Slots::default()
        })
    );
    assert!(st.entries.is_empty());
}

/// Design 22: a player who leaves and joins again is given the slots they
/// left with, not the new player's kit.
#[test]
fn a_player_who_rejoins_gets_the_slots_they_left_with() {
    use pbd_core::inventory::Stack;
    let (mut s, _) = server();
    let mut carried = Slots::default();
    carried.set(2, Some(Stack::new(Item::Block(Material::Stone), 9)));
    let host = s.join(0, &hello(1), Slots::default()).unwrap();
    let guest = s.join(1, &hello(2), carried.clone()).unwrap();
    assert!(s.leave(guest).is_some());
    s.drain();
    let again = s.join(2, &hello(2), Slots::default()).unwrap();
    assert_eq!(again, guest);
    assert_eq!(s.player(guest).unwrap().slots, carried);
    assert_eq!(
        to_player(&mut s, guest).last(),
        Some(&ToClient::Slots { slots: carried })
    );
    let _ = host;
}

/// Design 23: a remote player's dig makes a drop in the store, written with
/// the dig, and every player is told of it; the guest's pickup of it tells
/// every player what is left and sends the guest their slots holding it.
#[test]
fn a_guests_dig_drop_is_told_to_everyone_and_picked_once() {
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    let (cell, top) = dry_cells(&s, 1)[0];
    let was = s
        .column(&Edits::new(), cell)
        .unwrap()
        .material(top as usize);
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 1,
            request: Request::Dig { cell, layer: top },
        },
    );
    let sent = s.drain();
    let made: Vec<(To, ItemDrop)> = sent
        .iter()
        .filter_map(|(to, m)| match m {
            ToClient::Drop { drop } => Some((*to, *drop)),
            _ => None,
        })
        .collect();
    assert_eq!(made.len(), 2, "both players are told: {sent:?}");
    let drop = made[0].1;
    assert_eq!(made[1].1, drop);
    assert_eq!(drop.item, Item::Block(was));
    assert_eq!(st.drop(drop.id), Some(drop), "written with the dig");
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 2,
            request: Request::Pick { drop: drop.id },
        },
    );
    let sent = s.drain();
    let left: Vec<&ToClient> = sent
        .iter()
        .filter(|(_, m)| matches!(m, ToClient::DropLeft { .. }))
        .map(|(_, m)| m)
        .collect();
    assert_eq!(left.len(), 2, "both players are told");
    assert_eq!(
        left[0],
        &ToClient::DropLeft {
            id: drop.id,
            left: 0
        }
    );
    let Some((_, ToClient::Slots { slots })) = sent.last() else {
        panic!("the guest's slots come last: {sent:?}");
    };
    assert!(
        slots
            .iter()
            .flatten()
            .any(|stack| stack.item == Item::Block(was) && stack.count == 1)
    );
    // The host reaching the same drop is refused: it is gone.
    s.handle(
        &mut st,
        players[0],
        ToServer::Request {
            id: 3,
            request: Request::Pick { drop: drop.id },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| matches!(
        m,
        ToClient::Refused {
            id: 3,
            reason: Refusal::Gone
        }
    )));
}

/// Design 24: a pose goes to every other player and never back to its
/// sender; a player who leaves is told to everyone still in as gone.
#[test]
fn a_pose_goes_to_the_others_and_a_leaver_is_gone() {
    use pbd_core::net::protocol::Pose;
    use pbd_core::world_frame::{FrameId, WorldPos};
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2, 3], Slots::default());
    let pose = Pose {
        at: WorldPos::new(FrameId(0), glam::DVec3::new(0.0, 4800.0, 0.0)),
        yaw: 0.5,
        seat: Default::default(),
        pitch: -0.1,
    };
    s.handle(&mut st, players[1], ToServer::Presence { pose });
    let sent = s.drain();
    let to: Vec<To> = sent.iter().map(|(to, _)| *to).collect();
    assert_eq!(to, vec![To::Player(players[0]), To::Player(players[2])]);
    assert!(sent.iter().all(|(_, m)| *m
        == ToClient::Presence {
            player: players[1],
            pose
        }));
    assert_eq!(s.player(players[1]).unwrap().pose, Some(pose));
    s.leave(players[2]);
    let sent = s.drain();
    assert_eq!(sent.len(), 2);
    assert!(
        sent.iter()
            .all(|(_, m)| *m == ToClient::Gone { player: players[2] })
    );
}

/// Design 25: a guest's toss takes the stack from their slots, makes a drop
/// where they asked that everyone is told of, and sends them their slots.
#[test]
fn a_guests_toss_makes_a_drop_everyone_sees() {
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    let mut carried = Slots::default();
    carried.set(4, Some(Stack::new(Item::Block(Material::Stone), 6)));
    let players = joined(&mut s, &[1, 2], carried);
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 5,
            request: Request::Toss {
                slot: 4,
                count: 2,
                at_mm: [1_500, 4_800_250, -3_000],
            },
        },
    );
    let sent = s.drain();
    let drops: Vec<ItemDrop> = sent
        .iter()
        .filter_map(|(_, m)| match m {
            ToClient::Drop { drop } => Some(*drop),
            _ => None,
        })
        .collect();
    assert_eq!(drops.len(), 2, "both players are told: {sent:?}");
    let d = drops[0];
    assert_eq!((d.item, d.count), (Item::Block(Material::Stone), 2));
    assert_eq!(
        d.position,
        pbd_core::drops::scattered(glam::DVec3::new(1.5, 4800.25, -3.0), d.id)
    );
    assert_eq!(st.drop(d.id), Some(d));
    assert_eq!(
        s.player(players[1]).unwrap().slots.get(4).map(|s| s.count),
        Some(4)
    );
    assert!(matches!(sent.last(), Some((_, ToClient::Slots { .. }))));
    // More than the slot holds is refused and changes nothing.
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 6,
            request: Request::Toss {
                slot: 4,
                count: 9,
                at_mm: [0, 4_800_000, 0],
            },
        },
    );
    assert!(
        s.drain()
            .iter()
            .any(|(_, m)| matches!(m, ToClient::Refused { id: 6, .. }))
    );
    assert_eq!(st.drops.len(), 1);
}

/// Design 26: a guest sows on tilled soil through the server; the plot is
/// sent to everyone as a record; sowing again is refused while it grows; a
/// harvest before ripe is refused, and a ripe one gives the guest the crop.
#[test]
fn a_guests_crop_is_sown_sent_and_harvested_through_the_server() {
    use pbd_core::farming::{Crop, PLOT_KIND, Plot};
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    // A cell of tilled soil in a climate wheat grows in.
    let cells = dry_cells(&s, 40);
    let found = cells.iter().copied().find(|&(cell, top)| {
        let d = pbd_core::cell_key::key_direction(cell).unwrap();
        let h = column::layer_altitude(usize::from(top)) + 1.0;
        Crop::WHEAT.grows_in(pbd_core::farming::Climate::of(
            pbd_core::planet_gen::biome_at(&s.world.terrain, d, h),
        ))
    });
    let Some((cell, top)) = found else {
        panic!("no wheat ground among the dry cells");
    };
    st.edits.set(Edit {
        cell,
        layer: top,
        material: Material::Tilled,
    });
    let mut carried = Slots::default();
    carried.set(0, Some(Stack::new(Item::Good(Crop::WHEAT.row().seed), 2)));
    let players = joined(&mut s, &[1, 2], carried);
    let sow = |s: &mut Server, st: &mut MemoryStore, id| {
        s.handle(
            st,
            players[1],
            ToServer::Request {
                id,
                request: Request::Plant {
                    cell,
                    layer: top,
                    slot: 0,
                },
            },
        );
        s.drain()
    };
    let sent = sow(&mut s, &mut st, 1);
    let records: Vec<&Record> = sent
        .iter()
        .filter_map(|(_, m)| match m {
            ToClient::Record { record } => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(records.len(), 2, "both players are told: {sent:?}");
    let plot: Plot = records[0].read().unwrap();
    assert_eq!(plot.crop(), Some(Crop::WHEAT));
    assert_eq!(st.records.get(PLOT_KIND, u64::from(cell)), Some(records[0]));
    assert_eq!(
        s.player(players[1]).unwrap().slots.get(0).map(|s| s.count),
        Some(1)
    );
    let again = sow(&mut s, &mut st, 2);
    assert!(again.iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 2,
            reason: Refusal::Growing
        }));
    let reap = |s: &mut Server, st: &mut MemoryStore, id| {
        s.handle(
            st,
            players[1],
            ToServer::Request {
                id,
                request: Request::Harvest { cell },
            },
        );
        s.drain()
    };
    assert!(reap(&mut s, &mut st, 3).iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 3,
            reason: Refusal::NotRipe
        }));
    s.clock_s = 1.0e9;
    let got = reap(&mut s, &mut st, 4);
    assert!(
        got.iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 4, .. })),
        "{got:?}"
    );
    let produce = Item::Good(Crop::WHEAT.row().produce);
    assert!(
        s.player(players[1])
            .unwrap()
            .slots
            .iter()
            .flatten()
            .any(|stack| stack.item == produce)
    );
    let bare: Plot = st
        .records
        .get(PLOT_KIND, u64::from(cell))
        .unwrap()
        .read()
        .unwrap();
    assert_eq!(bare.crop(), None);
}

/// `crop-climate`: the server's planting check is the one rule. Chili is
/// refused on a place that is only temperate and sown on the owner's swamp
/// in the jungle's band (2026-12-05, 13.910 7.611, by Huatzico).
#[test]
fn chili_is_sown_on_a_jungle_swamp_and_refused_in_the_fields() {
    use pbd_core::farming::{Climate, Crop, Place};
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    let spot = pbd_core::geo::direction(pbd_core::geo::LatLon {
        lat: 13.910f32.to_radians(),
        lon: 7.611f32.to_radians(),
    });
    let swamp = key(pbd_core::cell_key::nearest(
        spot,
        s.world.terrain.finest_level,
    ))
    .unwrap();
    let swamp_top = s.column(&Edits::new(), swamp).unwrap().surface().unwrap() as u16;
    assert_eq!(
        s.place_of(swamp, swamp_top),
        Some(Place {
            biome: Some(Climate::Temperate),
            band: Some(Climate::Hot)
        })
    );
    let fields = dry_cells(&s, 40)
        .into_iter()
        .find(|&(cell, top)| {
            s.place_of(cell, top) == Some(Place::of_biome(pbd_core::planet_gen::Biome::Fields))
        })
        .expect("fields among the dry cells");
    for (cell, top) in [(swamp, swamp_top), fields] {
        st.edits.set(Edit {
            cell,
            layer: top,
            material: Material::Tilled,
        });
    }
    let mut carried = Slots::default();
    carried.set(0, Some(Stack::new(Item::Good(Crop::CHILI.row().seed), 2)));
    let players = joined(&mut s, &[1], carried);
    let mut sow = |s: &mut Server, (cell, layer): (u32, u16), id| {
        s.handle(
            &mut st,
            players[0],
            ToServer::Request {
                id,
                request: Request::Plant {
                    cell,
                    layer,
                    slot: 0,
                },
            },
        );
        s.drain()
    };
    let refused = sow(&mut s, fields, 1);
    assert!(
        refused.iter().any(|(_, m)| *m
            == ToClient::Refused {
                id: 1,
                reason: Refusal::Climate
            }),
        "{refused:?}"
    );
    let sown = sow(&mut s, (swamp, swamp_top), 2);
    assert!(
        sown.iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 2, .. })),
        "{sown:?}"
    );
}

/// `crop-water` task 2.2: the world takes up the water rule once; a joined
/// player's F with a water bucket is `Request::Water`, decided by the same
/// rule as the host's own, so both plot records hold the same moisture; the
/// bucket is a tenth used for each, in each player's own bucket record; a
/// sea bucket is refused as salt water.
#[test]
fn a_guest_and_the_host_water_by_one_rule() {
    use pbd_core::farming::water::{BUCKET_KIND, BucketSips, CROP_WATER_KIND};
    use pbd_core::farming::{Crop, PLOT_KIND, PLOT_SCHEMA, Plot};
    use pbd_core::goods::Good;
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    let since = s.open_crop_water(&mut st).expect("written");
    assert_eq!(since, 1000.0);
    s.clock_s = 2000.0;
    assert_eq!(s.open_crop_water(&mut st), Some(1000.0), "once a world");
    assert!(st.records.get(CROP_WATER_KIND, 0).is_some());
    let cells = dry_cells(&s, 2);
    for &(cell, top) in &cells {
        let plot = Plot::sown(top, Crop::WHEAT, 1500.0);
        st.records
            .put(Record::of(PLOT_KIND, u64::from(cell), PLOT_SCHEMA, &plot));
    }
    let mut carried = Slots::default();
    carried.set(0, Some(Stack::new(Item::Good(Good::WATER_BUCKET), 1)));
    let players = joined(&mut s, &[1, 2], carried.clone());
    let water = |s: &mut Server, st: &mut MemoryStore, player, id, cell| {
        s.handle(
            st,
            player,
            ToServer::Request {
                id,
                request: Request::Water { cell },
            },
        );
        s.drain()
    };
    let host = water(&mut s, &mut st, players[0], 1, cells[0].0);
    let guest = water(&mut s, &mut st, players[1], 2, cells[1].0);
    for (sent, id) in [(&host, 1), (&guest, 2)] {
        assert!(
            sent.iter()
                .any(|(_, m)| matches!(m, ToClient::Accepted { id: got, .. } if *got == id)),
            "{sent:?}"
        );
    }
    let read = |st: &MemoryStore, cell: u32| -> Plot {
        st.records
            .get(PLOT_KIND, u64::from(cell))
            .unwrap()
            .read()
            .unwrap()
    };
    let (a, b) = (read(&st, cells[0].0), read(&st, cells[1].0));
    assert!(a.moisture.is_some());
    assert_eq!(a.moisture, b.moisture, "the same rule for both");
    assert_eq!((a.moisture_s, a.grown_s), (b.moisture_s, b.grown_s));
    for p in [players[0], players[1]] {
        let used: BucketSips = st
            .records
            .get(BUCKET_KIND, u64::from(p))
            .unwrap()
            .read()
            .unwrap();
        assert_eq!(used.watered, 1);
    }
    // A sea bucket waters nothing.
    let mut sea = Slots::default();
    sea.set(0, Some(Stack::new(Item::Good(Good::SEA_BUCKET), 1)));
    s.players.get_mut(&players[1]).unwrap().slots = sea;
    let salt = water(&mut s, &mut st, players[1], 3, cells[1].0);
    assert!(salt.iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 3,
            reason: Refusal::SaltWater
        }));
    assert_eq!(read(&st, cells[1].0), b, "unchanged");
}

/// `building-planner` design 18: a joined player's F with an empty bucket at
/// a finished well is `Request::DrawWater`, decided by the core's one rule:
/// the bucket comes back full of fresh water and the well can be drawn from
/// again at once; no well there, or no empty bucket in hand, is refused.
#[test]
fn a_guest_draws_water_at_a_finished_well_again_and_again() {
    use pbd_core::building::{placed, well};
    use pbd_core::goods::Good;
    use pbd_core::inventory::Stack;
    let (mut s, mut st) = server();
    // A crew mission of water drawn (`hammers` design 13: counted where the
    // draw is answered).
    s.set_crew(
        draw_chain(),
        pbd_core::missions::crew::CrewProgress::default(),
    );
    let (cell, top) = dry_cells(&s, 1)[0];
    let mut empty = Slots::default();
    empty.set(0, Some(Stack::new(Item::Good(Good::BUCKET), 1)));
    let players = joined(&mut s, &[1], empty.clone());
    let draw = |s: &mut Server, st: &mut MemoryStore, id| {
        s.handle(
            st,
            players[0],
            ToServer::Request {
                id,
                request: Request::DrawWater { cell, layer: top },
            },
        );
        s.drain()
    };
    let refused = draw(&mut s, &mut st, 1);
    assert!(
        refused.iter().any(|(_, m)| *m
            == ToClient::Refused {
                id: 1,
                reason: Refusal::NoWell
            }),
        "{refused:?}"
    );
    st.records.put(placed(&well::windlass(cell, top)));
    for id in [2, 3] {
        let sent = draw(&mut s, &mut st, id);
        assert!(
            sent.iter()
                .any(|(_, m)| matches!(m, ToClient::Accepted { id: got, .. } if *got == id)),
            "{sent:?}"
        );
        let held = s.players[&players[0]].slots.held().map(|h| h.item);
        assert_eq!(held, Some(Item::Good(Good::WATER_BUCKET)));
        let full = draw(&mut s, &mut st, id + 10);
        assert!(full.iter().any(|(_, m)| *m
            == ToClient::Refused {
                id: id + 10,
                reason: Refusal::NoBucket
            }));
        s.players.get_mut(&players[0]).unwrap().slots = empty.clone();
    }
    // Two draws answered, one refused before the well stood: two counted.
    let crew = s.crew().unwrap();
    let mission = crew.chain.chain.get("draw").unwrap();
    assert_eq!(crew.progress.total(mission, 0), 2);
}

/// A crew chain of one objective: water drawn at a well three times.
fn draw_chain() -> pbd_core::missions::crew::CrewChain {
    use pbd_core::missions::crew::{CrewFile, CrewMissionEntry, CrewObjectiveEntry};
    let file = CrewFile {
        grace_s: 300.0,
        missions: vec![CrewMissionEntry {
            id: "draw".into(),
            needs: vec![],
            icon: String::new(),
            objectives: vec![CrewObjectiveEntry {
                kind: Kind::Draw,
                what: "water".into(),
                count: 3,
                hands: 1,
                each: 0,
            }],
        }],
    };
    let catalog = pbd_core::missions::Catalog {
        live: Kind::LIVE.into_iter().collect(),
        ..Default::default()
    };
    file.resolve(&catalog, &[]).expect("resolves")
}

/// Design 29: the digest rotation visits every region with an edit, in
/// order, and starts over; each digest goes to every player.
#[test]
fn the_digest_rotation_visits_every_region() {
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    assert_eq!(s.send_digest(&st), None, "no region has an edit yet");
    for (cell, top) in dry_cells(&s, 6) {
        let edit = Edit {
            cell,
            layer: top,
            material: Material::Air,
        };
        st.edits.set(edit);
        st.ledger.accept(edit, &st.edits);
    }
    s.drain();
    let regions = st.ledger.regions().regions();
    assert!(regions.len() > 1, "the cells span regions: {regions:?}");
    let sent: Vec<u32> = (0..regions.len() + 1)
        .filter_map(|_| s.send_digest(&st))
        .collect();
    assert_eq!(&sent[..regions.len()], &regions[..]);
    assert_eq!(sent[regions.len()], regions[0], "and starts over");
    let out = s.drain();
    assert_eq!(out.len(), 2 * sent.len());
    assert!(
        out.iter()
            .all(|(to, m)| players.iter().any(|p| *to == To::Player(*p))
                && matches!(m, ToClient::Digest { .. }))
    );
}

/// Design 30: with the checks set, a teleporting pose is logged and not
/// passed on, and a dig past reach is refused as a cheat while one within
/// it is taken; with no checks set, nothing is checked.
#[test]
fn the_cheat_checks_flag_a_teleport_and_a_reach_and_are_off_by_default() {
    use pbd_core::net::protocol::Pose;
    use pbd_core::world_frame::{FrameId, WorldPos};
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    let (cell, top) = dry_cells(&s, 1)[0];
    let radius = f64::from(s.world.terrain.radius_m);
    let ground = pbd_core::cell_key::key_direction(cell)
        .unwrap()
        .as_dvec3()
        .normalize()
        * (radius + f64::from(column::layer_altitude(usize::from(top))));
    let pose = |at: glam::DVec3| Pose {
        at: WorldPos::new(FrameId(0), at),
        yaw: 0.0,
        seat: Default::default(),
        pitch: 0.0,
    };
    let far = ground + glam::DVec3::new(500.0, 0.0, 0.0);
    // Off by default: a far pose is passed on and a far dig is taken.
    s.handle(&mut st, players[1], ToServer::Presence { pose: pose(far) });
    assert!(
        s.drain()
            .iter()
            .any(|(_, m)| matches!(m, ToClient::Presence { .. }))
    );
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 1,
            request: Request::Dig { cell, layer: top },
        },
    );
    assert!(
        s.drain()
            .iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 1, .. }))
    );
    assert!(s.flagged.is_empty());
    // Set: 8 m/s and 6 m.
    s.set_cheats(Cheats {
        max_speed_mps: Some(8.0),
        reach_m: Some(6.0),
    });
    s.tick(1.0);
    s.drain();
    s.handle(
        &mut st,
        players[1],
        ToServer::Presence { pose: pose(ground) },
    );
    assert!(
        !s.drain()
            .iter()
            .any(|(_, m)| matches!(m, ToClient::Presence { .. })),
        "500 m in a second is not passed on"
    );
    assert_eq!(s.flagged.len(), 1);
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 2,
            request: Request::Dig {
                cell,
                layer: top - 1,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 2,
            reason: Refusal::Cheat
        }));
    assert_eq!(s.flagged.len(), 2);
    // Walked back near the cell over 100 s: passed on, and the dig taken.
    s.tick(100.0);
    s.handle(
        &mut st,
        players[1],
        ToServer::Presence {
            pose: pose(ground + glam::DVec3::new(0.0, 1.0, 0.0)),
        },
    );
    s.handle(
        &mut st,
        players[1],
        ToServer::Request {
            id: 3,
            request: Request::Dig {
                cell,
                layer: top - 1,
            },
        },
    );
    assert!(
        s.drain()
            .iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 3, .. }))
    );
}

/// `player-character` 4.3: a player's look goes to every other player, a
/// player who joins later is sent it, and a look the townsfolk cannot draw
/// is ignored.
#[test]
fn a_players_look_reaches_everyone_and_a_late_joiner() {
    use pbd_core::townsfolk::character::rolled;
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    let look = rolled(&[5; 16]);
    s.handle(&mut st, players[1], ToServer::Look { look });
    let sent = s.drain();
    assert_eq!(
        sent,
        vec![(
            To::Player(players[0]),
            ToClient::Look {
                player: players[1],
                look
            }
        )]
    );
    let late = s.join(9, &hello(3), Slots::default()).unwrap();
    assert!(s.drain().contains(&(
        To::Player(late),
        ToClient::Look {
            player: players[1],
            look
        }
    )));
    let mut bad = look;
    bad.height_m = 3.0;
    s.handle(&mut st, players[0], ToServer::Look { look: bad });
    assert!(s.drain().is_empty());
    assert_eq!(s.player(players[0]).unwrap().look, None);
}

/// Design 31: a chat line is cleaned and sent to everyone, the speaker
/// too; a second line sooner than `CHAT_EVERY_S` is dropped, and an empty
/// one is never sent.
#[test]
fn a_chat_line_is_cleaned_and_sent_to_everyone_once_in_a_while() {
    use crate::{CHAT_EVERY_S, CHAT_MAX_CHARS, clean_chat};
    assert_eq!(clean_chat("  hello \t there\n"), Some("hello there".into()));
    assert_eq!(clean_chat(" \u{7} "), None);
    assert_eq!(
        clean_chat(&"x".repeat(CHAT_MAX_CHARS + 50)).map(|t| t.chars().count()),
        Some(CHAT_MAX_CHARS)
    );
    let (mut s, mut st) = server();
    let players = joined(&mut s, &[1, 2], Slots::default());
    let chats = |sent: Vec<(To, ToClient)>| -> Vec<(u32, String)> {
        sent.into_iter()
            .filter_map(|(_, m)| match m {
                ToClient::Chat { from, text } => Some((from, text)),
                _ => None,
            })
            .collect()
    };
    s.handle(
        &mut st,
        players[1],
        ToServer::Chat {
            text: " hi  all ".into(),
        },
    );
    let heard = chats(s.drain());
    assert!(!heard.is_empty());
    assert!(
        heard
            .iter()
            .all(|(from, text)| *from == players[1] && text == "hi all")
    );
    s.handle(
        &mut st,
        players[1],
        ToServer::Chat {
            text: "again".into(),
        },
    );
    assert!(chats(s.drain()).is_empty(), "too soon");
    s.tick(CHAT_EVERY_S + 0.01);
    s.handle(
        &mut st,
        players[1],
        ToServer::Chat {
            text: "again".into(),
        },
    );
    assert!(!chats(s.drain()).is_empty());
    s.handle(&mut st, players[0], ToServer::Chat { text: "   ".into() });
    assert!(chats(s.drain()).is_empty(), "nothing to say");
}

/// `early-power` design 13.9, task 2.7: the server alone publishes a share.
/// A guest shuts the sluice through the server; the host's tick, with the
/// core's rule, publishes the new share, and the guest draws its lamp from
/// the share it was sent and the networks it derives from its own edits.
/// Breaking a pole is an edit like any, and the next tick splits the line.
#[test]
fn the_server_alone_publishes_a_share() {
    use pbd_core::power::{self, PowerSettings};
    let (mut s, mut st) = server();
    let cells = dry_cells(&s, 1);
    let (mill_cell, top) = cells[0];
    let players = joined(&mut s, &[1, 2], Slots::default());
    let (host, guest) = (players[0], players[1]);
    // A mill, a pole beside it and a lamp beside the pole.
    let ring = pbd_core::roads::neighbours(mill_cell);
    let pole_cell = ring[0];
    let lamp_cell = *pbd_core::roads::neighbours(pole_cell)
        .iter()
        .find(|c| **c != mill_cell && !ring.contains(c))
        .unwrap();
    let layer = top + 1;
    for (cell, material) in [
        (mill_cell, Material::WaterMill),
        (pole_cell, Material::PowerPole),
        (lamp_cell, Material::ElectricLamp),
    ] {
        st.edits.set(Edit {
            cell,
            layer,
            material,
        });
    }
    let cfg = PowerSettings::default();
    // The host's tick: the core's rule over the store's records.
    let host_tick = |s: &mut Server, st: &MemoryStore| {
        let nodes = power::nodes_of(&st.edits);
        let nets = power::networks_on_planet(&nodes, &cfg.line);
        let mut supply = std::collections::BTreeMap::new();
        let mut loads = std::collections::BTreeMap::new();
        for n in &nodes {
            match n.kind {
                power::NodeKind::Mill => {
                    let open = power::sluice_open(&st.records, n.id);
                    supply.insert(n.id, power::mill_kw(&cfg.water_mill, 1.2, open, false));
                }
                power::NodeKind::Appliance => {
                    loads.insert(n.id, cfg.appliance(power::LAMP).unwrap().draw_kw);
                }
                _ => {}
            }
        }
        let shares: power::Shares = power::tick(&nets, &supply, &loads, &cfg)
            .into_iter()
            .map(|(k, v)| (k, v.share))
            .collect();
        s.publish_power(&shares);
        shares
    };
    // What the guest sees: the shares sent to it.
    let mut seen = power::Shares::new();
    let hear = |sent: Vec<(To, ToClient)>, seen: &mut power::Shares| {
        let mut heard = 0;
        for (to, m) in sent {
            if let (To::Player(p), ToClient::Power { network, share }) = (to, m)
                && p == guest
            {
                seen.insert(network, share);
                heard += 1;
            }
        }
        heard
    };
    let lamp = pbd_core::station::record_id(lamp_cell, layer);
    host_tick(&mut s, &st);
    assert_eq!(hear(s.drain(), &mut seen), 1);
    let guest_nets = power::networks_on_planet(&power::nodes_of(&st.edits), &cfg.line);
    assert_eq!(power::node_share(&guest_nets, &seen, lamp), 20, "lit");
    // Nothing moved: nothing is sent.
    host_tick(&mut s, &st);
    assert_eq!(hear(s.drain(), &mut seen), 0);
    // The guest shuts the sluice: the record, then the share on the tick.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 5,
            request: Request::Sluice {
                cell: mill_cell,
                layer,
                open: false,
            },
        },
    );
    let sent = s.drain();
    assert!(
        sent.iter().any(
            |(to, m)| *to == To::Player(guest) && matches!(m, ToClient::Accepted { id: 5, .. })
        ),
        "{sent:?}"
    );
    assert!(sent.iter().any(|(to, m)| *to == To::Player(host)
        && matches!(m, ToClient::Record { record } if record.kind == power::MILL_KIND)));
    assert_eq!(hear(sent, &mut seen), 0, "a request publishes no share");
    assert!(!power::sluice_open(
        &st.records,
        pbd_core::station::record_id(mill_cell, layer)
    ));
    host_tick(&mut s, &st);
    hear(s.drain(), &mut seen);
    assert_eq!(power::node_share(&guest_nets, &seen, lamp), 0, "dark");
    // A sluice asked of a pole is refused.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 6,
            request: Request::Sluice {
                cell: pole_cell,
                layer,
                open: true,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 6,
            reason: Refusal::NoMill
        }));
    // `early-power` design 15.4, 15.8: the guest sets the mill's clutch to
    // its shaft; the record keeps the sluice as it was, and a clutch asked
    // of a pole is refused.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 60,
            request: Request::Clutch {
                cell: mill_cell,
                layer,
                shaft: true,
            },
        },
    );
    let sent = s.drain();
    assert!(sent.iter().any(|(to, m)| *to == To::Player(host)
        && matches!(m, ToClient::Record { record } if record.kind == power::MILL_KIND)));
    let mill = power::mill_record(&st.records, pbd_core::station::record_id(mill_cell, layer));
    assert_eq!(mill.clutch, Some(power::Clutch::Shaft));
    assert!(!mill.sluice_open, "the sluice as it was left");
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 61,
            request: Request::Clutch {
                cell: pole_cell,
                layer,
                shaft: true,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 61,
            reason: Refusal::NoMill
        }));
    // A facing asked of a water mill is refused: it is a windmill's.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 62,
            request: Request::Facing {
                cell: mill_cell,
                layer,
                facing: 3,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 62,
            reason: Refusal::NoMill
        }));
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 63,
            request: Request::Clutch {
                cell: mill_cell,
                layer,
                shaft: false,
            },
        },
    );
    s.drain();
    // Open again, then the guest breaks the pole: two networks, the lamp's
    // with no supply.
    s.sluice(&mut st, host, 7, (mill_cell, layer), true)
        .unwrap();
    host_tick(&mut s, &st);
    hear(s.drain(), &mut seen);
    assert_eq!(power::node_share(&guest_nets, &seen, lamp), 20);
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 8,
            request: Request::Dig {
                cell: pole_cell,
                layer,
            },
        },
    );
    s.drain();
    let shares = host_tick(&mut s, &st);
    hear(s.drain(), &mut seen);
    let guest_nets = power::networks_on_planet(&power::nodes_of(&st.edits), &cfg.line);
    assert_eq!(shares.len(), 2, "two networks");
    assert_eq!(
        power::node_share(&guest_nets, &seen, lamp),
        0,
        "the lamp has no mill"
    );
    // A late joiner is sent every share.
    let late = s.join(9, &hello(3), Slots::default()).unwrap();
    let powers = to_player(&mut s, late)
        .into_iter()
        .filter(|m| matches!(m, ToClient::Power { .. }))
        .count();
    assert_eq!(powers, 2);
}

/// `early-automation` design 9: a guest's standing order and lever go
/// through the server by the core's rules, are journaled naming them and
/// sent to all; an order for a station that cannot run on its own, a recipe
/// made elsewhere, or a lever asked of a pole is refused.
#[test]
fn the_server_decides_a_standing_order_and_a_lever() {
    use pbd_core::automation;
    use pbd_core::net::protocol::recipe_hash;
    let (mut s, mut st) = server();
    let cells = dry_cells(&s, 1);
    let (mill_cell, top) = cells[0];
    let players = joined(&mut s, &[1, 2], Slots::default());
    let (host, guest) = (players[0], players[1]);
    let ring = pbd_core::roads::neighbours(mill_cell);
    let (lever_cell, pole_cell) = (ring[0], ring[1]);
    let layer = top + 1;
    for (cell, material) in [
        (mill_cell, Material::Windmill),
        (lever_cell, Material::Lever),
        (pole_cell, Material::PowerPole),
    ] {
        st.edits.set(Edit {
            cell,
            layer,
            material,
        });
    }
    let mill = pbd_core::station::record_id(mill_cell, layer);
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 3,
            request: Request::Order {
                cell: mill_cell,
                layer,
                recipe: recipe_hash("flour"),
            },
        },
    );
    let sent = s.drain();
    assert!(
        sent.iter().any(
            |(to, m)| *to == To::Player(guest) && matches!(m, ToClient::Accepted { id: 3, .. })
        )
    );
    assert!(sent.iter().any(|(to, m)| *to == To::Player(host)
        && matches!(m, ToClient::Record { record } if record.kind == automation::ORDER_KIND)));
    assert_eq!(
        automation::order_of(&st.records, mill).as_deref(),
        Some("flour")
    );
    // A recipe the windmill does not make.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 4,
            request: Request::Order {
                cell: mill_cell,
                layer,
                recipe: recipe_hash("sawn-planks"),
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 4,
            reason: Refusal::NoOrder
        }));
    // The lever off, then a lever asked of a pole.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 5,
            request: Request::Lever {
                cell: lever_cell,
                layer,
                on: false,
            },
        },
    );
    s.drain();
    assert!(!automation::switch_on(
        &st.records,
        pbd_core::station::record_id(lever_cell, layer)
    ));
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 6,
            request: Request::Lever {
                cell: pole_cell,
                layer,
                on: false,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| *m
        == ToClient::Refused {
            id: 6,
            reason: Refusal::NoSwitch
        }));
    // The order taken off.
    s.order(&mut st, host, 7, (mill_cell, layer), 0).unwrap();
    assert_eq!(automation::order_of(&st.records, mill), None);
}

/// Survival run 11: the server's columns, carved by the worms gathered once
/// for a region, are the columns a gather of each column's own makes, on a
/// walk of cells that leaves the region and re-gathers round a new centre.
#[test]
fn a_region_gather_makes_the_same_columns() {
    let (server, store) = server();
    let terrain = &server.world.terrain;
    let mut cells = 0;
    for n in 0..400u32 {
        let a = Address {
            face: 3,
            level: 11,
            i: 600 + n * 3,
            j: 400 + (n % 40) * 2,
        };
        let Some(cell) = key(a) else { continue };
        let direction = pbd_core::cell_key::key_direction(cell).unwrap();
        // The host's gather, as it would make it off the frame; every
        // other cell left without one, so both ways are read.
        if n % 2 == 0 && !server.worm_region_near(direction) {
            let region = worms::gather(&server.world.worms, terrain, direction, WORM_REGION_M);
            assert!(server.set_worm_region(direction, &WormField::DEFAULT, region));
        }
        let own = worms::gather(&server.world.worms, terrain, direction, 0.0);
        let expected = column::generate_edited(&own, &server.world.worms, terrain, direction, &[]);
        assert!(
            server.column(store.edits(), cell) == Some(expected),
            "cell {cell} ({a:?}) differs"
        );
        cells += 1;
    }
    assert!(cells > 300);
}

/// Town land (`town-growth` design 13): with a town's claim over a cell,
/// a guest's dig and place there are refused as town land, as the host's
/// are, and an edit made before the claim stays; in a plot the planner
/// gave the guest, the guest builds.
#[test]
fn a_guest_is_refused_on_town_land_and_builds_in_their_plot() {
    use pbd_core::town_growth::{GROWTH_LAYOUT, PLAN_KIND, Plot, PlotKind, SCHEMA, TownPlan};
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Stone), 4);
    let players = joined(&mut s, &[1, 2], slots);
    let (host, guest) = (players[0], players[1]);
    let (cell, top) = dry_cells(&s, 1)[0];
    // Before the town: the guest digs the top away.
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 1,
            request: Request::Dig { cell, layer: top },
        },
    );
    assert_eq!(st.entries.len(), 1);
    let old = st.edits.for_cell(cell).to_vec();
    let mut plan = TownPlan {
        centre: u64::from(cell),
        radius: 4,
        plots: Vec::new(),
        streets: Vec::new(),
        growth_layout: GROWTH_LAYOUT,
    };
    st.records.put(Record::of(PLAN_KIND, 73, SCHEMA, &plan));
    s.drain();
    let below = top - 1;
    for (who, id, request) in [
        (guest, 2, Request::Dig { cell, layer: below }),
        (
            guest,
            3,
            Request::Place {
                cell,
                layer: top,
                slot: 0,
            },
        ),
        (host, 4, Request::Dig { cell, layer: below }),
    ] {
        s.handle(&mut st, who, ToServer::Request { id, request });
        let out = s.drain();
        assert!(
            out.iter().any(|(to, m)| *to == To::Player(who)
                && matches!(m, ToClient::Refused { id: i, reason: Refusal::TownLand } if *i == id)),
            "request {id} by player {who} is refused as town land"
        );
    }
    assert_eq!(st.entries.len(), 1, "nothing more was journaled");
    assert_eq!(st.edits.for_cell(cell).to_vec(), old, "the old edit stays");
    // The planner gives the guest the cell: the guest places there; the
    // host still may not.
    plan.plots.push(Plot {
        cells: vec![u64::from(cell)],
        kind: PlotKind::House,
        by: Some(guest),
    });
    st.records.put(Record::of(PLAN_KIND, 73, SCHEMA, &plan));
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 5,
            request: Request::Place {
                cell,
                layer: top,
                slot: 0,
            },
        },
    );
    assert_eq!(st.entries.len(), 2, "the guest builds in their plot");
    s.drain();
    s.handle(
        &mut st,
        host,
        ToServer::Request {
            id: 6,
            request: Request::Dig { cell, layer: top },
        },
    );
    assert_eq!(st.entries.len(), 2, "not the host's plot");
}

#[test]
fn a_guests_growth_requests_go_through_the_server() {
    use pbd_core::town_growth::tree::{Growth, GrowthAct, TREE_KIND, TreeConfig};
    let cfg = TreeConfig::shipped();
    let weaver = cfg.nodes.iter().position(|n| n.id == "weaver").unwrap() as u16;
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Good(pbd_core::goods::Good::PLANKS), 10);
    slots.give(Item::Good(pbd_core::goods::Good::LOOSE_STONE), 10);
    slots.give(Item::Good(pbd_core::goods::Good::LOG), 10);
    let guest = joined(&mut s, &[1], slots)[0];
    let ask = |s: &mut Server, st: &mut _, id, act: GrowthAct, arg| {
        s.handle(
            st,
            guest,
            ToServer::Request {
                id,
                request: Request::Growth {
                    town: 73,
                    node: weaver,
                    act: act.code(),
                    arg,
                },
            },
        );
        s.drain()
    };
    // Taken: the record names it in hand and goes to all.
    let out = ask(&mut s, &mut st, 1, GrowthAct::Take, 0);
    assert!(
        out.iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 1, .. }))
    );
    assert!(
        out.iter()
            .any(|(_, m)| matches!(m, ToClient::Record { .. }))
    );
    let g: Growth = st.records.get(TREE_KIND, 73).unwrap().read().unwrap();
    assert_eq!(g.now.as_deref(), Some("weaver"));
    // A piece struck with an empty stash is paid from the pack.
    let out = ask(&mut s, &mut st, 2, GrowthAct::Strike, 1);
    assert!(
        out.iter()
            .any(|(_, m)| matches!(m, ToClient::Accepted { id: 2, .. }))
    );
    let g: Growth = st.records.get(TREE_KIND, 73).unwrap().read().unwrap();
    assert_eq!(g.placed.get("weaver"), Some(&1));
    // A node not open is refused.
    let row = cfg.nodes.iter().position(|n| n.id == "row").unwrap() as u16;
    s.handle(
        &mut st,
        guest,
        ToServer::Request {
            id: 3,
            request: Request::Growth {
                town: 73,
                node: row,
                act: GrowthAct::Take.code(),
                arg: 0,
            },
        },
    );
    assert!(s.drain().iter().any(|(_, m)| matches!(
        m,
        ToClient::Refused {
            id: 3,
            reason: Refusal::Growth
        }
    )));
}

fn place(s: &mut Server, st: &mut MemoryStore, id: u32, cell: u32, layer: u16, slot: u8) {
    s.handle(
        st,
        0,
        ToServer::Request {
            id,
            request: Request::Place { cell, layer, slot },
        },
    );
}

fn at(s: &Server, st: &MemoryStore, cell: u32, layer: u16) -> Material {
    s.column(&st.edits, cell)
        .unwrap()
        .material(usize::from(layer))
}

/// `falling-sand`: sand placed over air falls to the ground, the fall
/// journaled under the sand's author after the player's edit and sent to
/// everyone as changes.
#[test]
fn sand_placed_over_air_falls_and_is_journaled_as_the_sands() {
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Sand), 4);
    joined(&mut s, &[1], slots);
    let (cell, top) = dry_cells(&s, 1)[0];
    place(&mut s, &mut st, 1, cell, top + 3, 0);
    assert_eq!(at(&s, &st, cell, top + 1), Material::Sand);
    assert_eq!(at(&s, &st, cell, top + 3), Material::Air);
    let authors: Vec<String> = st.entries.iter().map(|e| e.0.token()).collect();
    let sand = sand_author(cell).token();
    assert_eq!(authors[0], "@p");
    assert!(authors[1..].iter().all(|a| *a == sand) && authors.len() == 3);
    let changes = s
        .drain()
        .into_iter()
        .filter(|(_, m)| matches!(m, ToClient::Change { .. }))
        .count();
    assert_eq!(changes, 3, "the place and its two writes");
}

/// `falling-sand`: digging the block under sand lets it down.
#[test]
fn digging_under_sand_lets_it_down() {
    let (mut s, mut st) = server();
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Stone), 1);
    slots.give(Item::Block(Material::Sand), 2);
    joined(&mut s, &[1], slots);
    let (cell, top) = dry_cells(&s, 1)[0];
    place(&mut s, &mut st, 1, cell, top + 1, 0);
    place(&mut s, &mut st, 2, cell, top + 2, 1);
    place(&mut s, &mut st, 3, cell, top + 3, 1);
    assert_eq!(at(&s, &st, cell, top + 3), Material::Sand, "on the stone");
    s.handle(
        &mut st,
        0,
        ToServer::Request {
            id: 4,
            request: Request::Dig {
                cell,
                layer: top + 1,
            },
        },
    );
    assert_eq!(at(&s, &st, cell, top + 1), Material::Sand);
    assert_eq!(at(&s, &st, cell, top + 2), Material::Sand);
    assert_eq!(at(&s, &st, cell, top + 3), Material::Air);
}

/// `falling-sand`, saves: sand already hanging in an old save opens where
/// it was and stays through an edit that does not reach it; a block placed
/// right under it brings it down.
#[test]
fn hanging_sand_in_an_old_save_falls_only_when_disturbed() {
    let (s0, _) = server();
    let cells = dry_cells(&s0, 2);
    let ((cell, top), (other, other_top)) = (cells[0], cells[1]);
    let mut old = Edits::new();
    old.set(Edit {
        cell,
        layer: top + 3,
        material: Material::Sand,
    });
    let (mut s, _) = server();
    let mut st = MemoryStore::new(old.clone());
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Sand), 2);
    joined(&mut s, &[1], slots);
    assert_eq!(st.edits.all(), old.all(), "opened unchanged");
    assert_eq!(at(&s, &st, cell, top + 3), Material::Sand);
    // An edit elsewhere, and one in its column that does not reach it.
    place(&mut s, &mut st, 1, other, other_top + 1, 0);
    place(&mut s, &mut st, 2, cell, top + 1, 0);
    assert_eq!(at(&s, &st, cell, top + 3), Material::Sand, "still hanging");
    assert_eq!(at(&s, &st, cell, top + 2), Material::Air);
    // Now right under it: sand at top + 2 stands on the sand at top + 1,
    // and the old sand rests on it. Nothing hangs.
    let (mut s, _) = server();
    let mut st = MemoryStore::new(old);
    let mut slots = Slots::default();
    slots.give(Item::Block(Material::Sand), 1);
    joined(&mut s, &[1], slots);
    place(&mut s, &mut st, 1, cell, top + 2, 0);
    assert_eq!(at(&s, &st, cell, top + 1), Material::Sand);
    assert_eq!(at(&s, &st, cell, top + 2), Material::Sand);
    assert_eq!(at(&s, &st, cell, top + 3), Material::Air);
}

/// `land-transport` design 33: the host's track and train records go to a
/// joined player once each, a changed one again, all of them to a player
/// who joins later with the tracks first, and a moving train's place to
/// everyone.
#[test]
fn the_hosts_railway_is_published_to_joined_players() {
    use pbd_core::rail::track::{TRACK_KIND, Track};
    use pbd_core::rail::train::TRAIN_KIND;
    let (mut s, mut st) = server();
    let guest = joined(&mut s, &[1], Slots::new())[0];
    let cell = pbd_core::roads::nearest_key(glam::Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let track = Track::start(1, cell, 4.0).unwrap();
    let train = Record {
        kind: TRAIN_KIND.into(),
        id: 9,
        schema: 1,
        body: "(track:1)".into(),
    };
    st.records.put(train.clone());
    st.records.put(track.record());
    let kinds = |sent: Vec<ToClient>| -> Vec<(String, u64)> {
        sent.into_iter()
            .filter_map(|m| match m {
                ToClient::Record { record } => Some((record.kind, record.id)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(s.publish_rail(&st), 2);
    assert_eq!(
        kinds(to_player(&mut s, guest)),
        [(TRACK_KIND.to_string(), 1), (TRAIN_KIND.to_string(), 9)]
    );
    // Nothing changed: nothing is sent.
    assert_eq!(s.publish_rail(&st), 0);
    assert!(to_player(&mut s, guest).is_empty());
    // A record that changed goes again, alone.
    st.records.put(Record {
        body: "(track:1,u:2.5)".into(),
        ..train
    });
    assert_eq!(s.publish_rail(&st), 1);
    assert_eq!(
        kinds(to_player(&mut s, guest)),
        [(TRAIN_KIND.to_string(), 9)]
    );
    // A player who joins later is sent the railway as published.
    let late = s.join(7, &hello(2), Slots::new()).unwrap();
    assert_eq!(
        kinds(to_player(&mut s, late)),
        [(TRACK_KIND.to_string(), 1), (TRAIN_KIND.to_string(), 9)]
    );
    // A moving train's place goes to both; a value that is not a number
    // goes to nobody.
    s.publish_train(9, 1, 3.25, 6.0);
    s.publish_train(9, 1, f64::NAN, 6.0);
    let sent = s.drain();
    assert_eq!(sent.len(), 2);
    assert!(sent.iter().all(|(_, m)| *m
        == ToClient::Train {
            train: 9,
            track: 1,
            u: 3.25,
            speed: 6.0
        }));
}
