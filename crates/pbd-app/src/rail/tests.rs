//! `land-transport` tasks 3.6, 3.7 and 3.9: the railway on a bare world. Track
//! laid and taken up with its good, a train and its loaded wagon through a
//! save, stoking and filling, coupling and uncoupling, a driven train, and
//! a save from before the railway unchanged.

use super::*;
use crate::saves::WorldSave;
use pbd_core::inventory::{Slots, Stack};
use pbd_core::rail::track::TRACK_KIND;
use pbd_core::vehicle::hold::{Place, shift};

fn world_with(save: WorldSave) -> World {
    let mut world = World::new();
    world.insert_resource(save);
    let mut fleet = Fleet::new(Default::default());
    fleet.spawned = true;
    world.insert_resource(fleet);
    world.insert_resource(Rails::default());
    world.insert_resource(RailClaim::default());
    world.insert_resource(Pace::default());
    world.insert_resource(PlanetRenderFrame::default());
    world.insert_resource(Hotbar(Slots::new()));
    world.insert_resource(Messages::<Did>::default());
    world
}

fn temp_root(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("pbd-rail-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// A cell well away from the pentagons, and its middle on the ground.
fn a_cell(world: &World) -> (u32, DVec3) {
    let cell = roads::nearest_key(Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let up = roads::centre(cell).unwrap().as_dvec3();
    let ground = ground_at(world, up * sea_m(world));
    (cell, up * ground)
}

/// `n` cells in a straight line, level, as track `id`.
fn flat_track(id: u64, n: usize) -> Track {
    let s = settings();
    let a = roads::nearest_key(Vec3::new(0.31, 0.88, 0.27)).unwrap();
    let mut cells = vec![a, roads::neighbours(a)[0]];
    while cells.len() < n {
        let k = cells.len();
        cells.push(track::straight_on(cells[k - 2], cells[k - 1]).unwrap());
    }
    let mut t = Track::start(id, cells[0], 4.0).unwrap();
    for cell in &cells[1..] {
        t = t.extended(s, *cell, 4.0, true).unwrap();
    }
    t
}

/// A world with a level track of `n` cells laid and written.
fn with_track(world: &mut World, n: usize) -> u64 {
    let t = flat_track(1, n);
    let sea = sea_m(world);
    {
        let mut save = world.resource_mut::<WorldSave>();
        save.note_record_kinds(&[(TRACK_KIND, TRACK_SCHEMA)]);
        assert!(save.store(&Author::Player(0), vec![t.record()]).is_some());
    }
    let serial = world.resource::<WorldSave>().serial();
    let mut rails = world.resource_mut::<Rails>();
    rails.loaded = Some(serial);
    rails.tracks.insert(1, Laid::new(t, sea));
    1
}

/// The point on a track `d` metres along it.
fn along(world: &World, id: u64, d: f64) -> DVec3 {
    let line = &world.resource::<Rails>().tracks[&id].line;
    line.at(line.on(d)).0
}

fn hold_good(world: &mut World, slot: usize, good: Good, count: u16) {
    let mut bar = world.resource_mut::<Hotbar>();
    bar.0.set(slot, Some(Stack::new(Item::Good(good), count)));
    bar.0.select(slot);
}

fn count(world: &World, good: Good) -> u32 {
    world.resource::<Hotbar>().0.count(Item::Good(good))
}

/// Task 3.6: a cell of track laid takes one `rail-track` and writes its
/// record with the hands; laying on a cell that has track is refused and
/// keeps the good; the cell taken up gives the good back and the record is
/// gone.
#[test]
fn track_is_laid_refused_and_taken_up_with_its_good() {
    let mut world = world_with(WorldSave::memory_only());
    world.resource_mut::<Rails>().loaded = Some(0);
    hold_good(&mut world, 0, Good::RAIL_TRACK, 3);
    let (cell, on) = a_cell(&world);
    let id = lay(&mut world, on).expect("the first cell of a new track");
    assert_eq!(count(&world, Good::RAIL_TRACK), 2, "one good laid");
    {
        let rails = world.resource::<Rails>();
        assert_eq!(rails.tracks[&id].track.cells, vec![cell]);
        let save = world.resource::<WorldSave>();
        assert_eq!(track::tracks(&save.records).len(), 1);
        assert_eq!(
            save.carried
                .as_ref()
                .map(|s| s.count(Item::Good(Good::RAIL_TRACK))),
            Some(2),
            "the hands in the same line"
        );
    }
    let refused = lay(&mut world, on);
    assert_eq!(refused, Err(track::Refused::Taken.text()));
    assert_eq!(
        count(&world, Good::RAIL_TRACK),
        2,
        "a refusal keeps the good"
    );
    // With no track in hand nothing is laid beside it either.
    world.resource_mut::<Hotbar>().0 = Slots::new();
    let beside = roads::centre(roads::neighbours(cell)[0])
        .unwrap()
        .as_dvec3()
        * on.length();
    let before = world.resource::<Rails>().tracks[&id].track.len();
    assert!(lay(&mut world, beside).is_err());
    assert_eq!(world.resource::<Rails>().tracks[&id].track.len(), before);
    hold_good(&mut world, 0, Good::RAIL_TRACK, 2);
    take_up_cell(&mut world, id, true).expect("the only cell comes up");
    assert_eq!(count(&world, Good::RAIL_TRACK), 3, "the good back");
    assert!(world.resource::<Rails>().tracks.is_empty());
    assert!(track::tracks(&world.resource::<WorldSave>().records).is_empty());
}

/// Task 3.7: a car is set down from its good, coupled to the train whose
/// end it is set by, and taken up again from the end; a loaded wagon is
/// emptied first and a train under a car keeps the track's end cell down.
#[test]
fn cars_are_set_down_coupled_and_taken_up() {
    let mut world = world_with(WorldSave::memory_only());
    let track = with_track(&mut world, 12);
    hold_good(&mut world, 0, Good::by_code("tank-engine").unwrap(), 1);
    let look = {
        let line = &world.resource::<Rails>().tracks[&track].line;
        line.at(line.on(15.0)).1
    };
    let at = along(&world, track, 15.0);
    let engine =
        set_down(&mut world, CarKind::TankEngine, at, look).expect("an engine on the rail");
    assert_eq!(count(&world, Good::by_code("tank-engine").unwrap()), 0);
    assert_eq!(world.resource::<Rails>().trains.len(), 1);
    // A wagon set down by its rear end couples to it.
    hold_good(&mut world, 1, Good::by_code("wagon").unwrap(), 1);
    let (train_id, lo) = {
        let rails = world.resource::<Rails>();
        let r = rails.trains.values().next().unwrap();
        let (lo, _) = r.train.stretch(&rails.tracks[&track].line, settings());
        (r.train.id, lo)
    };
    let behind = along(&world, track, lo - 2.5);
    let wagon = set_down(&mut world, CarKind::Wagon, behind, look).expect("a wagon behind it");
    {
        let rails = world.resource::<Rails>();
        assert_eq!(rails.trains.len(), 1, "one train of both");
        let cars = &rails.trains[&train_id].train.cars;
        assert_eq!(cars.len(), 2);
        assert!(cars.iter().any(|c| c.id == engine) && cars.iter().any(|c| c.id == wagon));
        let saved = train::trains(&world.resource::<WorldSave>().records);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].cars.len(), 2, "written as one train");
    }
    assert!(world.resource::<Fleet>().next_id > wagon.max(engine));
    // Off the track there is nothing to set a car on.
    hold_good(&mut world, 2, Good::by_code("coach").unwrap(), 1);
    let off = at + look.cross(at.normalize()).normalize() * 12.0;
    assert_eq!(
        set_down(&mut world, CarKind::Coach, off, look),
        Err(tr("rail.no_track_here"))
    );
    assert_eq!(count(&world, Good::by_code("coach").unwrap()), 1);
    // A loaded wagon is not taken up.
    {
        let mut save = world.resource_mut::<WorldSave>();
        let mut slots = Slots::new();
        slots.set(3, Some(Stack::new(Item::Good(Good::LOG), 10)));
        let mut hold = crate::vehicles::hold::read_sized(&save, wagon, settings().wagon.hold);
        shift(&mut slots, &mut hold, Place::Carried(3), Place::Hold(0), 10);
        assert!(crate::vehicles::hold::store(
            &mut save, wagon, &hold, &slots
        ));
    }
    assert_eq!(take_up_car(&mut world, wagon), Err(tr("rail.empty_first")));
    assert_eq!(
        world.resource::<Rails>().trains[&train_id].train.cars.len(),
        2
    );
    // The engine, at the other end, comes up, and the wagon is still there.
    world.resource_mut::<Hotbar>().0 = Slots::new();
    take_up_car(&mut world, engine).expect("an end car comes up");
    assert_eq!(count(&world, Good::by_code("tank-engine").unwrap()), 1);
    let rails = world.resource::<Rails>();
    assert_eq!(rails.trains[&train_id].train.cars.len(), 1);
    assert_eq!(rails.trains[&train_id].train.cars[0].id, wagon);
}

/// Task 3.7: a laid track and a train with fuel in its tender and goods
/// in its wagon are where they were when the world is opened again.
#[test]
fn a_track_and_a_loaded_train_survive_a_reopening() {
    let root = temp_root("reload");
    let slot = crate::saves::create(&root, "Rail", 7).unwrap();
    let (engine, wagon, u_before);
    {
        let mut world = world_with(WorldSave::open(root.clone(), slot.clone()));
        let track = with_track(&mut world, 14);
        hold_good(&mut world, 0, Good::by_code("tank-engine").unwrap(), 1);
        hold_good(&mut world, 1, Good::by_code("wagon").unwrap(), 1);
        let look = {
            let line = &world.resource::<Rails>().tracks[&track].line;
            line.at(line.on(20.0)).1
        };
        let at = along(&world, track, 20.0);
        engine = set_down(&mut world, CarKind::TankEngine, at, look).unwrap();
        let lo = {
            let rails = world.resource::<Rails>();
            let r = rails.trains.values().next().unwrap();
            r.train.stretch(&rails.tracks[&track].line, settings()).0
        };
        let behind = along(&world, track, lo - 2.5);
        wagon = set_down(&mut world, CarKind::Wagon, behind, look).unwrap();
        hold_good(&mut world, 2, Good::COAL, 4);
        assert_eq!(stoke(&mut world, engine), Ok(tr("rail.stoked")));
        hold_good(&mut world, 3, Good::WATER_BUCKET, 1);
        assert_eq!(fill(&mut world, engine), Ok(tr("rail.filled")));
        assert_eq!(count(&world, Good::BUCKET), 1, "the empty bucket back");
        assert_eq!(count(&world, Good::WATER_BUCKET), 0);
        assert!(count(&world, Good::COAL) < 4, "the fuel left the pack");
        {
            let mut slots = world.resource::<Hotbar>().0.clone();
            slots.set(8, Some(Stack::new(Item::Good(Good::LOG), 30)));
            let mut save = world.resource_mut::<WorldSave>();
            let mut hold = crate::vehicles::hold::read_sized(&save, wagon, settings().wagon.hold);
            shift(&mut slots, &mut hold, Place::Carried(8), Place::Hold(5), 30);
            assert!(crate::vehicles::hold::store(
                &mut save, wagon, &hold, &slots
            ));
        }
        u_before = world
            .resource::<Rails>()
            .trains
            .values()
            .next()
            .unwrap()
            .train
            .u;
        world.resource_mut::<WorldSave>().drain();
    }
    let listed = crate::saves::list(&root);
    let mut world = world_with(WorldSave::open(root.clone(), listed[0].clone()));
    world.resource_mut::<Fleet>().next_id = 1;
    load(&mut world);
    let rails = world.resource::<Rails>();
    assert_eq!(rails.tracks.len(), 1);
    assert_eq!(rails.tracks[&1].track.len(), 14);
    assert_eq!(rails.trains.len(), 1);
    let t = &rails.trains.values().next().unwrap().train;
    assert_eq!(t.cars.len(), 2);
    assert!((t.u - u_before).abs() < 1e-9, "where it stood");
    let e = t.cars.iter().find(|c| c.id == engine).unwrap();
    assert!(
        e.tender.is_some_and(|x| x.steaming(0.0)),
        "fire and water kept"
    );
    assert!(rails.riding.is_none(), "nobody aboard after a reload");
    let save = world.resource::<WorldSave>();
    let hold = crate::vehicles::hold::read_sized(save, wagon, settings().wagon.hold);
    assert_eq!(
        hold.get(5),
        Some(Stack::new(Item::Good(Good::LOG), 30)),
        "loaded as it was"
    );
    assert!(
        world.resource::<Fleet>().next_id > t.id.max(engine).max(wagon),
        "the counter is over every train and car"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Task 3.7: a train of three is uncoupled into two and they couple again
/// when one meets the other; each car is in exactly one saved train
/// throughout.
#[test]
fn a_train_is_uncoupled_and_coupled_again() {
    let mut world = world_with(WorldSave::memory_only());
    let track = with_track(&mut world, 16);
    let line = world.resource::<Rails>().tracks[&track].line.clone();
    let mut t = Train {
        id: 50,
        track,
        u: line.on(30.0),
        facing: 1.0,
        cars: vec![
            Car::new(51, CarKind::TankEngine),
            Car::new(52, CarKind::Coach),
            Car::new(53, CarKind::Wagon),
        ],
        speed: 0.0,
        run_m: 0.0,
    };
    t.cars[0].tender = Some(pbd_core::steam::Tender {
        fuel_s: 600.0,
        water_s: 600.0,
        at_s: 0.0,
    });
    world.resource_mut::<Fleet>().next_id = 60;
    world
        .resource_mut::<Rails>()
        .trains
        .insert(50, Running::new(t));
    assert!(write(&mut world, 50));
    assert_eq!(uncouple(&mut world, 50, 2), Ok(tr("rail.uncoupled")));
    let rear = {
        let rails = world.resource::<Rails>();
        assert_eq!(rails.trains.len(), 2);
        assert_eq!(rails.trains[&50].train.cars.len(), 2);
        let rear = rails.trains.values().find(|r| r.train.id != 50).unwrap();
        assert_eq!(rear.train.cars.len(), 1);
        assert_eq!(rear.train.cars[0].id, 53);
        rear.train.id
    };
    let cars_saved = |world: &World| {
        let mut ids: Vec<u64> = train::trains(&world.resource::<WorldSave>().records)
            .iter()
            .flat_map(|t| t.cars.iter().map(|c| c.id).collect::<Vec<_>>())
            .collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(cars_saved(&world), vec![51, 52, 53]);
    assert!(couple(&mut world, 50, rear));
    let rails = world.resource::<Rails>();
    assert_eq!(rails.trains.len(), 1);
    assert_eq!(rails.trains[&50].train.cars.len(), 3);
    assert_eq!(cars_saved(&world), vec![51, 52, 53]);
    assert_eq!(
        train::trains(&world.resource::<WorldSave>().records).len(),
        1
    );
}

/// Task 3.7: an engine with fire and water runs under its regulator and is
/// stopped by the end of the track; with none it does not move. Stepping
/// down leaves the train where it is and writes it.
#[test]
fn a_train_runs_on_steam_and_stays_when_left() {
    let mut world = world_with(WorldSave::memory_only());
    let track = with_track(&mut world, 16);
    let line = world.resource::<Rails>().tracks[&track].line.clone();
    let s = settings();
    let cold = Train {
        id: 70,
        track,
        u: line.on(12.0),
        facing: 1.0,
        cars: vec![Car::new(71, CarKind::TankEngine)],
        speed: 0.0,
        run_m: 0.0,
    };
    let mut hot = cold.clone();
    hot.cars[0].tender = Some(pbd_core::steam::Tender {
        fuel_s: 900.0,
        water_s: 900.0,
        at_s: 0.0,
    });
    assert!(!cold.steaming(0.0));
    assert!(hot.steaming(0.0));
    let mut stood = cold.clone();
    for _ in 0..120 {
        stood.step(&line, s, 1.0, false, &[], 1.0 / 60.0);
    }
    assert!((stood.u - cold.u).abs() < 1e-9, "no steam, no run");
    let mut ran = hot.clone();
    let mut moved = 0.0;
    for _ in 0..3600 {
        moved += ran.step(&line, s, 1.0, true, &[], 1.0 / 60.0).moved_m;
    }
    assert!(moved > 5.0, "it ran {moved} m");
    assert!(ran.speed.abs() < 0.05, "stopped at the end of the track");
    let (_, hi) = ran.stretch(&line, s);
    assert!(hi <= line.length() + 1e-6, "never past the rail's end");
    // Aboard and down again: the train is there, and in the save.
    world
        .resource_mut::<Rails>()
        .trains
        .insert(70, Running::new(hot));
    board(&mut world, 71);
    assert_eq!(world.resource::<Rails>().riding.map(|r| r.car), Some(71));
    assert_eq!(world.resource::<Pace>().cap_mps, Some(0.0));
    step_down(&mut world);
    assert!(world.resource::<Rails>().riding.is_none());
    assert_eq!(world.resource::<Pace>().cap_mps, None);
    assert!(world.resource::<Rails>().trains.contains_key(&70));
    let saved = train::trains(&world.resource::<WorldSave>().records);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].id, 70);
}

/// Task 3.9: a save from before the railway holds no rail record. It
/// opens with no track and no train, and the fleet's counter where it was.
#[test]
fn a_save_from_before_the_railway_opens_unchanged() {
    let root = temp_root("old");
    let slot = crate::saves::create(&root, "Old", 3).unwrap();
    {
        let save = WorldSave::open(root.clone(), slot.clone());
        save.drain();
    }
    let listed = crate::saves::list(&root);
    let save = WorldSave::open(root.clone(), listed[0].clone());
    let lines = save.records.iter().count();
    let mut world = world_with(save);
    world.resource_mut::<Fleet>().next_id = 9;
    world.resource_mut::<Fleet>().dirty = false;
    load(&mut world);
    let rails = world.resource::<Rails>();
    assert!(rails.tracks.is_empty() && rails.trains.is_empty());
    assert!(rails.loaded.is_some());
    assert_eq!(world.resource::<Fleet>().next_id, 9);
    assert!(!world.resource::<Fleet>().dirty);
    assert_eq!(
        world.resource::<WorldSave>().records.iter().count(),
        lines,
        "opening wrote nothing"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Task 3.5: every baked part the railway draws reads from the file, is
/// textured from the settlement set, and has whole normals and a UV for
/// every vertex.
#[test]
fn every_baked_part_reads_textured_with_whole_normals() {
    let rows: Vec<PropRow> = ron::from_str(RAIL_PROPS_RON).unwrap();
    let baked = crate::models::read_glb(RAIL_PROPS).unwrap();
    assert_eq!(rows.len(), baked.len(), "a row for every mesh");
    let textures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/textures/settlement");
    for row in &rows {
        let mesh = baked
            .iter()
            .find(|m| m.name == row.model)
            .unwrap_or_else(|| panic!("no mesh {}", row.model));
        assert!(!mesh.positions.is_empty() && !mesh.indices.is_empty());
        assert_eq!(mesh.normals.len(), mesh.positions.len(), "{}", row.model);
        assert_eq!(mesh.uvs.len(), mesh.positions.len(), "{}", row.model);
        for n in &mesh.normals {
            let len = Vec3::from_array(*n).length();
            assert!((len - 1.0).abs() < 1e-3, "{}: a normal of {len}", row.model);
        }
        assert!(
            textures.join(format!("{}.png", row.texture)).is_file(),
            "{} has its texture {}",
            row.model,
            row.texture
        );
    }
    let parts: std::collections::BTreeSet<&str> = rows.iter().map(|r| r.part.as_str()).collect();
    for kind in [CarKind::TankEngine, CarKind::Coach, CarKind::Wagon] {
        assert!(parts.contains(kind.model()), "{}", kind.model());
    }
    for part in ["rail_wheel_drive", "rail_wheel_carry", "buffer_stop"] {
        assert!(parts.contains(part), "{part}");
    }
    for name in [span::BED, span::SLEEPER, span::RAIL] {
        assert!(textures.join(format!("{name}.png")).is_file(), "{name}");
    }
}

/// `--lay-rail` (design 35): the capture instrument lays a straight track
/// through the player's own laying and sets the three cars on it as one
/// train, and leaves no good in the pack.
#[test]
fn the_capture_row_is_a_track_with_the_three_cars_coupled() {
    let mut world = world_with(WorldSave::memory_only());
    let (_, on) = a_cell(&world);
    let up = on.normalize();
    let eye = on + up * 1.7;
    let flat = up.cross(DVec3::X).normalize();
    let track = capture::place(&mut world, eye, flat, 12, 8.0).expect("a track is laid");
    let rails = world.resource::<Rails>();
    assert_eq!(rails.tracks[&track].track.len(), 12);
    let on_it: Vec<&Running> = rails
        .trains
        .values()
        .filter(|r| r.train.track == track)
        .collect();
    assert_eq!(on_it.len(), 1, "the three cars are one train");
    let mut kinds: Vec<&str> = on_it[0].train.cars.iter().map(|c| c.kind.code()).collect();
    assert_eq!(kinds[1], "wagon", "the freight car is next to the engine");
    kinds.sort_unstable();
    assert_eq!(kinds, ["coach", "tank-engine", "wagon"]);
    assert!(world.resource::<Hotbar>().0.iter().all(|s| s.is_none()));
    // It is on the durable path, as a hand-laid track is.
    let save = world.resource::<WorldSave>();
    assert_eq!(track::tracks(&save.records).len(), 1);
    assert_eq!(train::trains(&save.records).len(), 1);
}
