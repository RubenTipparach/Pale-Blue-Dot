//! `vehicle-yards` 8.4 and 8.5 in the app: a finished hangar's bench works
//! and an unfinished one does not; a preset rolls out, its parts gone and
//! its record back after a reload; a failing design and a short pack are
//! refused.

use super::*;
use crate::builds::Builds;
use crate::construction::{load, set_out};
use pbd_core::building::hangar::HangarPlan;
use pbd_core::vehicle::aircraft::PlanePart;
use pbd_core::vehicle::aircraft::plane::Check;

/// A hangar in a fresh save on disk, every piece built but those `held`:
/// the save, the root, its slot, the sites and the builds.
fn hangar(
    name: &str,
    held: Option<Part>,
) -> (
    WorldSave,
    std::path::PathBuf,
    crate::saves::Slot,
    Sites,
    Builds,
) {
    let root = std::env::temp_dir().join(format!("pbd-hangar-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = crate::saves::create(&root, "Hangar", 36).unwrap();
    let data = load();
    let preset = data.presets.yard("hangar").unwrap().clone();
    let d = bevy::math::Vec3::new(0.31, 0.62, -0.72).normalize();
    let origin = pbd_core::roads::nearest_key(d).unwrap();
    let body = hangar::site_body(
        &preset,
        HangarPlan {
            preset: "hangar".into(),
            floor: 200,
        },
        origin,
        0,
    );
    let mut save = WorldSave::open(root.clone(), slot.clone());
    let id = set_out(&mut save, &body).unwrap();
    let mut sites = Sites::default();
    sites.follow(&save);
    let pieces: Vec<Piece> = sites.by_id[&id]
        .charted
        .iter()
        .map(|(_, p)| p.clone())
        .filter(|p| held.is_none() || yard::part_of(p) != held)
        .collect();
    let mut builds = Builds::default();
    builds.follow_save(&save);
    assert!(builds.place(&mut save, pieces));
    (save, root, slot, sites, builds)
}

fn pack(design: &PlaneDesign, less: Option<PlanePart>) -> Slots {
    let mut s = Slots::default();
    for (part, n) in roll::bill(design) {
        let n = n - u32::from(less == Some(part));
        assert_eq!(
            s.give(Item::Good(part.good()), n as u16),
            0,
            "room for {part:?}"
        );
    }
    s
}

#[test]
fn a_finished_hangars_bench_works_and_an_unfinished_ones_does_not() {
    let data = load();
    let (_, root, _, sites, builds) = hangar("bench", None);
    let benches = benches(&sites, &data.presets, &builds.pieces);
    assert_eq!(benches.len(), 1);
    assert!(benches[0].working && !benches[0].airship);
    assert!(benches[0].parking().is_some());
    let _ = std::fs::remove_dir_all(&root);
    let (_, root, _, sites, builds) = hangar("lampless", Some(Part::HangarLamp));
    let benches = benches(&sites, &data.presets, &builds.pieces);
    assert_eq!(benches.len(), 1, "the bench stands");
    assert!(!benches[0].working, "but the hangar is not finished");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_preset_rolls_out_its_parts_taken_and_comes_back() {
    let data = load();
    let config = AircraftConfig::shipped().unwrap();
    let (mut save, root, slot, sites, builds) = hangar("roll", None);
    let bench = benches(&sites, &data.presets, &builds.pieces).remove(0);
    let sharky = config.plane_preset("sharky").unwrap();
    let carried = pack(&sharky, None);
    let out = roll_out(
        &mut save,
        &config,
        &bench,
        &sharky,
        config.plane_livery("sharky"),
        &carried,
    )
    .expect("rolled out");
    for p in roll::bill(&sharky).keys() {
        assert_eq!(out.carried.count(Item::Good(p.good())), 0, "{p:?} taken");
    }
    // Parked on the apron, upright, its nose out of the doors.
    let (at, turn) = bench.parking().unwrap();
    assert!((DVec3::from(out.record.position) - at).length() < 1e-6);
    let up = at.normalize();
    assert!((DQuat::from_array(out.record.orientation) * DVec3::Y).angle_between(up) < 1e-3);
    assert!(turn.is_normalized());
    // A second craft on the same apron is refused.
    let again = roll_out(
        &mut save,
        &config,
        &bench,
        &sharky,
        Livery::default(),
        &pack(&sharky, None),
    );
    assert_eq!(again.unwrap_err(), Refused::Occupied);
    // Through the durable path: the aircraft file after a reload.
    save.drain();
    let back = WorldSave::open(root.clone(), slot);
    let file = back.aircraft.clone().expect("an aircraft file");
    assert_eq!(file.aircraft.len(), 1);
    assert_eq!(file.aircraft[0].livery.number, "106");
    match file.aircraft[0].open(&config).unwrap() {
        pbd_core::vehicle::aircraft::record::Design::Plane(d) => assert_eq!(d, sharky),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        back.carried
            .as_ref()
            .map(|c| c.count(Item::Good(PlanePart::Wing.good()))),
        Some(0)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failing_design_a_short_pack_and_an_unfinished_hangar_are_refused() {
    let data = load();
    let config = AircraftConfig::shipped().unwrap();
    let (mut save, root, _, sites, builds) = hangar("refuse", None);
    let bench = benches(&sites, &data.presets, &builds.pieces).remove(0);
    let mut bumble = config.plane_preset("bumble").unwrap();
    bumble.cells.remove(&(1, 5));
    let carried = pack(&bumble, None);
    assert_eq!(
        roll_out(
            &mut save,
            &config,
            &bench,
            &bumble,
            Livery::default(),
            &carried
        )
        .unwrap_err(),
        Refused::Fails(Check::NoTailRotor)
    );
    let gull = config.plane_preset("gull").unwrap();
    let short = pack(&gull, Some(PlanePart::Float));
    assert!(matches!(
        roll_out(&mut save, &config, &bench, &gull, Livery::default(), &short),
        Err(Refused::Short {
            part: PlanePart::Float,
            ..
        })
    ));
    let unfinished = Bench {
        working: false,
        ..bench
    };
    assert_eq!(
        roll_out(
            &mut save,
            &config,
            &unfinished,
            &gull,
            Livery::default(),
            &pack(&gull, None)
        )
        .unwrap_err(),
        Refused::Unfinished
    );
    assert_eq!(save.aircraft, None, "nothing written");
    let _ = std::fs::remove_dir_all(&root);
}
